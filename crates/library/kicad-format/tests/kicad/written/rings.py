"""Writes down on which copper layers the vias of boards have a ring: as KiCad opens a board, and once it has filled the areas.

Usage: rings.py <output.json> <board.kicad_pcb>...
"""

import json
import sys

import pcbnew
import wx

# KiCad would show its remarks in windows and wait for someone to close them.
wx.Log.SetActiveTarget(wx.LogStderr())


def rings(board):
    copper = [layer for layer in board.GetEnabledLayers().CuStack()]
    vias = [track for track in board.GetTracks() if track.Type() == pcbnew.PCB_VIA_T]
    has_ring = lambda via, layer: via.IsOnLayer(layer) and via.FlashLayer(layer)
    origin = board.GetDesignSettings().GetAuxOrigin()
    return [
        {
            "at": [via.GetX() - origin.x, origin.y - via.GetY()],
            "net": via.GetNetname(),
            "layers": [pcbnew.LSET.Name(layer) for layer in copper if has_ring(via, layer)],
        }
        for via in vias
    ]


def opened_and_filled(path):
    board = pcbnew.LoadBoard(path)
    opened = rings(board)
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    board.BuildConnectivity()
    return {"opened": opened, "filled": rings(board)}


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    with open(output, "w", encoding="utf-8") as file:
        json.dump([opened_and_filled(path) for path in paths], file)
