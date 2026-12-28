"""Lets KiCad write the factory files of boards, without what allsmith leaves out when it reads them.

Usage: factory.py <output.json> <board.kicad_pcb>...

Saves each board again with its areas filled anew, and once more in the folder "bare" beside it with areas that are
empty. What KiCad writes goes into a folder "kicad" beside each of the two, and with the endings and slots that JLCPCB
expects into a folder "order". The output says where the first footprint of each board lies on its sheet.
"""

import json
import pathlib
import subprocess
import sys

import pcbnew
import wx

# KiCad shows its remarks, such as on missing fonts, in windows and waits for someone to close them.
wx.Log.EnableLogging(False)

OTHER_LAYERS = "F.Mask,F.Paste,F.SilkS,B.Mask,B.Paste,B.SilkS,Edge.Cuts"


def simplify(board):
    texts = [*board.GetDrawings()]
    for footprint in board.GetFootprints():
        texts += [*footprint.GraphicalItems(), *footprint.GetFields()]
    for text in texts:
        if text.GetClass() in ("PCB_TEXT", "PCB_FIELD"):
            text.SetKeepUpright(True)
            text.SetMirrored(pcbnew.IsBackLayer(text.GetLayer()))
    for pad in board.GetPads():
        is_custom = pad.GetShape(pcbnew.F_Cu) == pcbnew.PAD_SHAPE_CUSTOM
        shape = pad.GetAnchorPadShape(pcbnew.F_Cu) if is_custom else pad.GetShape(pcbnew.F_Cu)
        pad.SetThermalSpokeAngleDegrees(45 if shape == pcbnew.PAD_SHAPE_CIRCLE else 90)
    for zone in board.Zones():
        zone.SetCornerSmoothingType(pcbnew.ZONE_SETTINGS.CORNER_SMOOTHING_NO_SMOOTHING)


def export(path, what, *options):
    command = [pathlib.Path(sys.executable).with_name("kicad-cli.exe"), "pcb", "export", what, *options, path]
    subprocess.run(command, check=True, capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW)


def write(path):
    board = pcbnew.LoadBoard(str(path))
    simplify(board)
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    pcbnew.SaveBoard(str(path), board)
    copper = ",".join(pcbnew.LSET.Name(layer) for layer in board.GetEnabledLayers().CuStack())
    for zone in board.Zones():
        zone.UnFill()
    bare = path.parent / "bare" / path.name
    bare.parent.mkdir()
    pcbnew.SaveBoard(str(bare), board)

    target = path.parent / "kicad"
    export(path, "gerbers", "--no-protel-ext", "--layers", f"{copper},{OTHER_LAYERS}", "-o", target)
    export(path, "drill", "--excellon-separate-th", "--excellon-oval-format", "route", "-o", target)
    export(path, "pos", "--format", "csv", "--units", "mm", "--exclude-dnp", "-o", target / "positions.csv")
    export(bare, "gerbers", "--no-protel-ext", "--layers", copper, "-o", bare.parent / "kicad")
    order = path.parent / "order"
    export(path, "gerbers", "--layers", f"{copper},{OTHER_LAYERS}", "-o", order)
    export(path, "drill", "--excellon-separate-th", "--excellon-oval-format", "alternate", "-o", order)
    first = board.GetFootprints()[0].GetPosition()
    return [first.x, first.y]


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    with open(output, "w", encoding="utf-8") as file:
        json.dump([write(pathlib.Path(path)) for path in paths], file)
