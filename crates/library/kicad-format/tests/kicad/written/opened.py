"""Writes down what KiCad knows after opening boards that we wrote, and saves each of them again.

Usage: opened.py <output.json> <board.kicad_pcb>...

Beside every board comes a folder `again` with what KiCad makes of it. Lengths are nanometres.
"""

import json
import os
import sys

import pcbnew
import wx

# KiCad would show its remarks in windows and wait for someone to close them.
wx.Log.SetActiveTarget(wx.LogStderr())


def net_class(net):
    chosen = net.GetNetClassSlow()
    return {
        "name": chosen.GetName(),
        "clearance": chosen.GetClearance(),
        "track_width": chosen.GetTrackWidth(),
        "via_diameter": chosen.GetViaDiameter(),
        "via_hole": chosen.GetViaDrill(),
    }


def minimum(settings):
    return {
        "clearance": settings.m_MinClearance,
        "track_width": settings.m_TrackMinWidth,
        "via_diameter": settings.m_ViasMinSize,
        "hole": settings.m_MinThroughDrill,
        "ring": settings.m_ViasMinAnnularWidth,
        "copper_to_edge": settings.m_CopperEdgeClearance,
        "copper_to_hole": settings.m_HoleClearance,
        "hole_to_hole": settings.m_HoleToHoleMin,
        "spokes": settings.m_MinResolvedSpokes,
    }


def filled(board):
    surfaces = []
    for zone in board.Zones():
        for layer in zone.GetLayerSet().Seq():
            if not zone.GetIsRuleArea() and zone.HasFilledPolysForLayer(layer):
                area = zone.m_Uuid.AsString()
                surface = zone.GetFilledPolysList(layer).Area()
                surfaces.append({"area": area, "layer": pcbnew.LSET.Name(layer), "surface": surface})
    return surfaces


def opened(path):
    board = pcbnew.LoadBoard(path)
    folder = os.path.join(os.path.dirname(path), "again")
    os.mkdir(folder)
    result = {
        "classes": {str(name): net_class(net) for name, net in board.GetNetsByName().items() if str(name)},
        "minimum": minimum(board.GetDesignSettings()),
        "filled": filled(board),
    }
    assert pcbnew.SaveBoard(os.path.join(folder, os.path.basename(path)), board)
    return result


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    with open(output, "w", encoding="utf-8") as file:
        json.dump([opened(path) for path in paths], file)
