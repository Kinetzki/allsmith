"""Lets KiCad check boards: as they are, without their tracks, and with mistakes in them.

Usage: checks.py <output.json> <board.kicad_pcb>...

Puts each of the three into a folder of its own beside the board. The output says for each of them where it lies, where
its first footprint lies on KiCad's sheet, and what KiCad has found.
"""

import collections
import json
import math
import pathlib
import re
import subprocess
import sys

import pcbnew
import wx

# KiCad shows its remarks, such as on missing fonts, in windows and waits for someone to close them.
wx.Log.EnableLogging(False)

MM = 1_000_000
# KiCad lists each hole of a component under another one. For us all of them are one problem, so the component is named.
OF_HOLES = ["pth_inside_courtyard", "npth_inside_courtyard"]


def spread(items, count):
    """Some of them from all over the board, always the same ones."""
    return items[len(items) // (2 * count) :: max(len(items) // count, 1)][:count]


def xy(point):
    return point.x, point.y


def vector(x, y):
    return pcbnew.VECTOR2I(round(x), round(y))


def add_track(board, layer, start, end, net):
    track = pcbnew.PCB_TRACK(board)
    track.SetLayer(layer)
    track.SetWidth(MM // 4)
    track.SetStart(start)
    track.SetEnd(end)
    track.SetNetCode(net)
    board.Add(track)


def add_via(board, at, net):
    via = pcbnew.PCB_VIA(board)
    via.SetPosition(at)
    via.SetWidth(6 * MM // 10)
    via.SetDrill(3 * MM // 10)
    via.SetNetCode(net)
    board.Add(via)


def put_mistakes_into(board):
    tracks = [one for one in board.GetTracks() if one.GetClass() == "PCB_TRACK" and one.GetLength() > MM]
    # A pad that KiCad calls unconnected has no net on our boards, unless another one shares it.
    has_net = lambda pad: pad.GetNetCode() > 0 and not pad.GetNetname().startswith("unconnected-(")
    pads = [pad for pad in board.GetPads() if has_net(pad)]
    removed, moved = spread(tracks, 9)[::2], spread(tracks, 9)[1::2]
    for track in moved:
        (ax, ay), (bx, by) = xy(track.GetStart()), xy(track.GetEnd())
        aside = 0.15 * MM / math.dist((ax, ay), (bx, by))
        track.Move(vector((ay - by) * aside, (bx - ax) * aside))
    for pad in spread([pad for pad in pads if pad.IsOnLayer(pcbnew.F_Cu)], 4):
        others = [other for other in pads if other.IsOnLayer(pcbnew.F_Cu) and other.GetNetCode() != pad.GetNetCode()]
        other = min(others, key=lambda other: math.dist(xy(other.GetPosition()), xy(pad.GetPosition())))
        add_track(board, pcbnew.F_Cu, pad.GetPosition(), other.GetPosition(), pad.GetNetCode())
    for pad in spread([pad for pad in pads if pad.GetAttribute() == pcbnew.PAD_ATTRIB_PTH], 4):
        x, y = xy(pad.GetPosition())
        add_via(board, vector(x + pad.GetDrillSize().x / 2 + 0.25 * MM, y), pad.GetNetCode())
    first, second, *others = [one for one in board.GetFootprints() if one.GetPadCount() > 1]
    first.SetPosition(second.GetPosition() + vector(0.3 * MM, 0.2 * MM))
    pins = lambda footprint: [pad for pad in footprint.Pads() if pad.GetAttribute() == pcbnew.PAD_ATTRIB_PTH]
    with_pins = max(others, key=lambda footprint: len(pins(footprint)))
    flat = [one for one in others if one.GetPadCount() >= 8 and not any(pad.HasHole() for pad in one.Pads())]
    behind = min(flat, key=lambda footprint: footprint.GetPadCount())
    # The first pin can stand at the edge of the board, and pads beyond it are another mistake.
    behind.SetPosition(pins(with_pins)[0].GetPosition() + vector(1 * MM, 0))
    if behind.GetLayer() == with_pins.GetLayer():
        behind.Flip(behind.GetPosition(), pcbnew.FLIP_DIRECTION_TOP_BOTTOM)
    return removed


def described(board):
    """What each item is, in the same words as in checks.rs, and to which component each pad belongs."""
    at = lambda point: f"{point.x},{point.y}"
    names, owners = {}, {}
    for track in board.GetTracks():
        ends = " ".join(sorted([at(track.GetStart()), at(track.GetEnd())]))
        kind = "via" if track.GetClass() == "PCB_VIA" else f"track {pcbnew.LSET.Name(track.GetLayer())}"
        names[track.m_Uuid.AsString()] = f"{kind} {ends}"
    for footprint in board.GetFootprints():
        names[footprint.m_Uuid.AsString()] = f"footprint {footprint.GetReference()} {at(footprint.GetPosition())}"
        for pad in footprint.Pads():
            name = f"pad {footprint.GetReference()} {pad.GetNumber()} {at(pad.GetPosition())}"
            names[pad.m_Uuid.AsString()] = name
            owners[pad.m_Uuid.AsString()] = names[footprint.m_Uuid.AsString()]
    for zone in board.Zones():
        names[zone.m_Uuid.AsString()] = f"area {at(zone.GetCornerPosition(0))}"
    for drawing in board.GetDrawings():
        names[drawing.m_Uuid.AsString()] = "edge" if drawing.GetLayer() == pcbnew.Edge_Cuts else drawing.GetClass()
    return names, owners


def nets_of(board):
    """The names of nets as KiCad's files have them, for each name as its reports show it."""
    return {pad.GetNetnameMsg(): pad.GetNetname() for pad in board.GetPads()}


def use_our_rules(project):
    """Our model has no pairs of tracks that may be nearer to each other, and no pads that need fewer spokes. It always
    looks for holes under components, whatever a project says."""
    settings = json.loads(project.read_text(encoding="utf-8"))
    settings["board"]["design_settings"].setdefault("rules", {})["min_resolved_spokes"] = 2
    settings["board"]["design_settings"].setdefault("rule_severities", {}).update(dict.fromkeys(OF_HOLES, "error"))
    for one in settings["net_settings"]["classes"]:
        one["diff_pair_gap"] = 10.0
    project.write_text(json.dumps(settings), encoding="utf-8")


# Each of them gives back the tracks that still have to be removed.
VARIANTS = {
    "routed": lambda board: [],
    "unrouted": lambda board: list(board.GetTracks()),
    "mistakes": put_mistakes_into,
}


def prepared(path, variant):
    board = pcbnew.LoadBoard(str(path))
    copy = path.parent / variant / path.name
    copy.parent.mkdir()
    removed = VARIANTS[variant](board)
    return board, copy, removed, *described(board), nets_of(board), xy(board.GetFootprints()[0].GetPosition())


def checked(copy, names, owners, nets):
    report = copy.with_suffix(".json")
    options = ["--format", "json", "--severity-all", "--all-track-errors", "--refill-zones"]
    command = [pathlib.Path(sys.executable).with_name("kicad-cli.exe"), "pcb", "drc", *options, "-o", report, copy]
    subprocess.run(command, check=True, capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW)
    found = json.loads(report.read_text(encoding="utf-8"))
    problems = []
    for one in found["violations"]:
        measured = re.search(r"actual (-?[\d.]+(?:e-?\d+)?)", one["description"])
        named = {**names, **owners} if one["type"] in OF_HOLES else names
        items = {named.get(item["uuid"], "something drawn") for item in one["items"]} - {"edge"}
        problems.append({"rule": one["type"], "items": [*items], "measured": float(measured[1]) if measured else None})
    # Which two of many items an open connection names is a matter of taste.
    shown = (re.search(r"\[.*\]", one["items"][0]["description"])[0] for one in found["unconnected_items"])
    return {"problems": problems, "open": collections.Counter(nets[net] for net in shown)}


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    variants = [prepared(pathlib.Path(path), variant) for path in paths for variant in VARIANTS]
    found = []
    # From the first one on that is removed, Python no longer knows of which kind KiCad's objects are.
    for board, copy, removed, names, owners, nets, first in variants:
        for track in removed:
            board.Remove(track)
        pcbnew.SaveBoard(str(copy), board)
        # Whoever opens a board gives the nets of pads to the tracks that touch them.
        pcbnew.SaveBoard(str(copy), pcbnew.LoadBoard(str(copy)))
        # KiCad has written the rules of the board that it opened beside each copy.
        use_our_rules(copy.with_suffix(".kicad_pro"))
        found.append({"board": str(copy), "first": first, **checked(copy, names, owners, nets)})
    with open(output, "w", encoding="utf-8") as file:
        json.dump(found, file)
