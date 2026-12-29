"""Writes down what KiCad finds on boards, for comparing it with what allsmith reads.

Usage: measure.py <output.json> <board.kicad_pcb>...

Lengths are nanometres and y points down, as in KiCad.
"""

import json
import os
import sys
import tempfile
from collections import defaultdict

import pcbnew
import wx

# KiCad would show its remarks, such as on missing fonts, in windows and wait for someone to close them.
wx.Log.SetActiveTarget(wx.LogStderr())

# How far a straight piece may be away from the curve that it stands for (A126).
CURVE_ERROR = 5000


def xy(point):
    return [point.x, point.y]


def edges(box):
    return [box.GetLeft(), box.GetTop(), box.GetRight(), box.GetBottom()]


def names(layers):
    return [pcbnew.LSET.Name(layer) for layer in layers.Seq()]


class Marks:
    """How many texts and how many pieces of drawings lie on each layer."""

    def __init__(self):
        self.texts = defaultdict(int)
        self.drawings = defaultdict(int)

    def take(self, item):
        kind = type(item).__name__
        if kind == "PCB_SHAPE":
            for name in names(item.GetLayerSet()):
                self.drawings[name] += 1
        elif kind == "PCB_TEXTBOX":
            self.drawings[pcbnew.LSET.Name(item.GetLayer())] += item.IsBorderEnabled()
            self.take_text(item)
        elif kind == "PCB_TEXT" or (kind == "PCB_FIELD" and item.IsVisible()):
            self.take_text(item)

    def take_text(self, text):
        """allsmith draws a text stroke by stroke when it does not read right from its side."""
        name = pcbnew.LSET.Name(text.GetLayer())
        reads_right = text.IsMirrored() == name.startswith("B.")
        is_of_component = type(text).__name__ == "PCB_FIELD" and (text.IsReference() or text.IsValue())
        if not text.GetShownText(True):
            return
        if reads_right or is_of_component:
            self.texts[name] += 1
        else:
            self.drawings[name] += text.GetEffectiveTextShape().GetIndexableSubshapeCount()

    def result(self):
        return {"texts": self.texts, "drawings": self.drawings}


def pad(item, copper):
    layers = [layer for layer in copper if item.IsOnLayer(layer)]
    has_number = layers and item.GetAttribute() != pcbnew.PAD_ATTRIB_NPTH
    hole = item.GetEffectiveHoleShape() if item.HasHole() else None
    if item.IsNPTHWithNoCopper():
        layers = []
    return {
        "number": item.GetNumber() if has_number else "",
        "net": item.GetNetname() if has_number else "",
        "at": xy(item.GetPosition() if hole else item.ShapePos(pcbnew.F_Cu)),
        "angle": item.GetOrientationDegrees(),
        "hole": hole and [*xy(hole.GetSeg().A), *xy(hole.GetSeg().B), hole.GetWidth()],
        "copper": {pcbnew.LSET.Name(layer): edges(item.GetEffectiveShape(layer).BBox()) for layer in layers},
    }


def footprint(item, copper):
    marks = Marks()
    for mark in [*item.GetFields(), *item.GraphicalItems()]:
        marks.take(mark)
    reference = item.Reference()
    return {
        "reference": item.GetReference(),
        "at": xy(item.GetPosition()),
        "angle": item.GetOrientationDegrees(),
        "is_on_back": item.IsFlipped(),
        "reference_at": xy(reference.GetTextPos()),
        "reference_angle": reference.GetDrawRotation().AsDegrees(),
        "pads": [pad(own, copper) for own in item.Pads()],
        **marks.result(),
    }


def via(item, copper):
    layers = [item.TopLayer(), item.BottomLayer()]
    return {
        "at": xy(item.GetPosition()),
        "diameter": max(item.GetWidth(layer) for layer in copper if item.IsOnLayer(layer)),
        "hole": item.GetDrillValue(),
        "layers": [pcbnew.LSET.Name(layer) for layer in layers],
        "rings": [pcbnew.LSET.Name(layer) for layer in copper if item.IsOnLayer(layer) and item.FlashLayer(layer)],
        "net": item.GetNetname(),
    }


def bans(zone):
    marks = {
        "tracks": zone.GetDoNotAllowTracks(),
        "vias": zone.GetDoNotAllowVias(),
        "pads": zone.GetDoNotAllowPads(),
        "areas": zone.GetDoNotAllowZoneFills(),
        "footprints": zone.GetDoNotAllowFootprints(),
    }
    return [what for what, is_banned in marks.items() if zone.GetIsRuleArea() and is_banned]


def area(zone, copper):
    outline = zone.Outline()
    chains = [outline.COutline(0), *(outline.CHole(0, hole) for hole in range(outline.HoleCount(0)))]
    return {
        "net": zone.GetNetname(),
        "layers": [pcbnew.LSET.Name(layer) for layer in copper if zone.IsOnLayer(layer)],
        "priority": zone.GetAssignedPriority(),
        "bans": bans(zone),
        "corners": [[xy(chain.CPoint(index)) for index in range(chain.PointCount())] for chain in chains],
        "has_curves": any(chain.ArcCount() for chain in chains),
    }


def is_kept(zone):
    """Of the other kinds, allsmith knows none."""
    if zone.IsTeardropArea():
        return False
    return not zone.GetIsRuleArea() or bool(bans(zone))


def outline(board):
    polygons = pcbnew.SHAPE_POLY_SET()
    if not board.GetBoardPolygonOutlines(polygons, False):
        return []
    return [
        [polygons.COutline(index).Area(), *(polygons.CHole(index, hole).Area() for hole in range(polygons.HoleCount(index)))]
        for index in range(polygons.OutlineCount())
    ]


def origin(board):
    """Where the origin of allsmith has to lie (A188). To be called last, because it changes the board."""
    chosen = board.GetDesignSettings().GetAuxOrigin()
    if chosen.x or chosen.y:
        return xy(chosen)
    shapes = [*board.GetDrawings(), *(shape for item in board.GetFootprints() for shape in item.GraphicalItems())]
    boxes = []
    for shape in shapes:
        if type(shape).__name__ == "PCB_SHAPE" and shape.IsOnLayer(pcbnew.Edge_Cuts):
            shape.SetWidth(0)
            boxes.append(edges(shape.GetBoundingBox()))
    return [min(box[0] for box in boxes), max(box[3] for box in boxes)] if boxes else None


def stackup(board):
    """How thick the layers are. KiCad's Python only learns it from the job file that goes to factories."""
    if not board.GetDesignSettings().m_HasStackup:
        return None
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "job.gbrjob")
        pcbnew.GERBER_JOBFILE_WRITER(board).CreateJobFile(path)
        with open(path, encoding="utf-8") as file:
            layers = json.load(file)["MaterialStackup"]
    # Print and solder paste have no thickness.
    layers = [(layer["Type"], round(layer["Thickness"] * 1e6)) for layer in layers if "Thickness" in layer]
    return {
        "copper": [thickness for kind, thickness in layers if kind == "Copper"],
        "total": sum(thickness for _, thickness in layers),
    }


def measure(board):
    copper = list(board.GetEnabledLayers().CuStack())
    marks = Marks()
    for item in board.GetDrawings():
        marks.take(item)

    vias = []
    # By net and layer: the length, and by how much it may be shorter because its curves are cut short.
    tracks = defaultdict(lambda: defaultdict(lambda: [0.0, 0.0]))
    for item in board.GetTracks():
        if type(item).__name__ == "PCB_VIA":
            vias.append(via(item, copper))
            continue
        length = tracks[item.GetNetname()][pcbnew.LSET.Name(item.GetLayer())]
        length[0] += item.GetLength()
        if type(item).__name__ == "PCB_ARC" and item.GetRadius() > 0:
            length[1] += item.GetLength() * CURVE_ERROR / (3 * item.GetRadius())
        for name in names(item.GetLayerSet()):
            if name.endswith(".Mask"):
                marks.drawings[name] += 1

    zones = [*board.Zones(), *(zone for item in board.GetFootprints() for zone in item.Zones())]
    for zone in zones:
        if is_kept(zone) and not zone.GetIsRuleArea() and not zone.IsOnCopperLayer():
            for layer in zone.GetLayerSet().Seq():
                marks.drawings[pcbnew.LSET.Name(layer)] += zone.GetFilledPolysList(layer).OutlineCount()

    return {
        "copper_layers": board.GetCopperLayerCount(),
        "thickness": board.GetDesignSettings().GetBoardThickness(),
        "stackup": stackup(board),
        "outline": outline(board),
        "footprints": [footprint(item, copper) for item in board.GetFootprints()],
        "vias": vias,
        "tracks": tracks,
        "areas": [area(zone, copper) for zone in zones if is_kept(zone) and zone.IsOnCopperLayer()],
        **marks.result(),
        "origin": origin(board),
    }


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    with open(output, "w", encoding="utf-8") as file:
        json.dump([measure(pcbnew.LoadBoard(path)) for path in paths], file)
