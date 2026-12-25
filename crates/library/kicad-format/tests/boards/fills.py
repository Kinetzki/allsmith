"""Lets KiCad fill the copper areas of boards anew, because those in a file can be old, and writes down their surfaces.

Usage: fills.py <output.json> <board.kicad_pcb>...
"""

import json
import sys

import pcbnew
import wx

# KiCad would show its remarks, such as on missing fonts, in windows and wait for someone to close them.
wx.Log.SetActiveTarget(wx.LogStderr())


def fills(board):
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    is_copper_area = lambda zone: zone.IsOnCopperLayer() and not zone.GetIsRuleArea() and not zone.IsTeardropArea()
    return [
        {
            "net": zone.GetNetname(),
            "surfaces": {
                pcbnew.LSET.Name(layer): zone.GetFilledPolysList(layer).Area()
                for layer in board.GetEnabledLayers().CuStack()
                if zone.IsOnLayer(layer)
            },
        }
        for zone in board.Zones()
        if is_copper_area(zone)
    ]


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    with open(output, "w", encoding="utf-8") as file:
        json.dump([fills(pcbnew.LoadBoard(path)) for path in paths], file)
