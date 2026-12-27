import { useMemo } from "react";

import type { CircuitStep } from "../../shared/contract";
import { IDLE, type Selecting, selectingTool } from "../../shared/flat/selecting";
import type { FlatTool } from "../../shared/flat/tool";
import { useItemSelection } from "../../shared/state/itemSelection";
import { useRoutedBoard } from "../../shared/state/routing";
import { usePlaceRequester } from "../../shared/state/simulationPanel";
import { change } from "./changes";
import { type CircuitTool, editor, useEditor } from "./editor";
import type { OpenPage } from "./model/open";
import { alsoPointing } from "./pointing";
import { onlyToSelect, subjectsOf } from "./subjects";
import { componentTool, nextUnit } from "./tools/component";
import type { SymbolInHand, SymbolPicture } from "./tools/inHand";
import { leaveOpenTool } from "./tools/leaveOpen";
import { netNameTool } from "./tools/netName";
import { supplyTool } from "./tools/supply";
import { textTool } from "./tools/text";
import { wireTool } from "./tools/wire";

/** What the pointer and the keys do on the open page, by the tool that is chosen. */
export function useCircuitTool(open: OpenPage | undefined, picture?: SymbolPicture): FlatTool | undefined {
  const tool = useEditor((state) => state.tool);
  const selected = useItemSelection((state) => state.selected);
  const isLocked = useRoutedBoard(open && { type: "circuit", id: open.circuit.id }) !== undefined;
  const isPlaceRequested = usePlaceRequester() !== undefined;
  return useMemo(() => {
    if (!open) return undefined;
    return isLocked || isPlaceRequested ? lookingTool(tool, open) : toolOf(tool, open, picture);
  }, [tool, open, picture, selected, isLocked, isPlaceRequested]);
}

/** Selects, and changes nothing. What was in the user's hands is put back. */
function lookingTool(tool: CircuitTool, open: OpenPage): FlatTool {
  const doing = tool.type === "select" && tool.doing.type === "framing" ? tool.doing : IDLE;
  const become = (next: Selecting) => editor.set({ tool: { type: "select", doing: next } });
  return alsoPointing(selectingTool(doing, become, onlyToSelect(subjectsOf(open))), open);
}

/** The symbol of the library that the open tool is about to place. */
export function symbolInHand(tool: CircuitTool, open: OpenPage | undefined): SymbolInHand | undefined {
  if (tool.type === "supply" && tool.doing.kind) {
    return { symbol: tool.doing.kind.symbol, unit: 1, hold: tool.doing.hold };
  }
  if (tool.type === "place" && tool.doing.chosen && open) {
    return { symbol: tool.doing.chosen.symbol, unit: nextUnit(open, tool.doing).unit, hold: tool.doing.hold };
  }
  return undefined;
}

function toolOf(tool: CircuitTool, open: OpenPage, picture: SymbolPicture | undefined): FlatTool {
  const become = (next: CircuitTool) => editor.set({ tool: next });
  const send = (steps: CircuitStep[], label: string) => change(open.circuit.id, steps, label);
  switch (tool.type) {
    case "select":
      return alsoPointing(
        selectingTool(tool.doing, (doing) => become({ type: "select", doing }), subjectsOf(open)),
        open,
      );
    case "place":
      return componentTool(tool.doing, { open, send, become: (doing) => become({ type: "place", doing }) }, picture);
    case "wire":
      return wireTool(tool.doing, { open, send, become: (doing) => become({ type: "wire", doing }) });
    case "net_name":
      return netNameTool(tool.doing, { open, send, become: (doing) => become({ type: "net_name", doing }) });
    case "supply":
      return supplyTool(tool.doing, { open, send, become: (doing) => become({ type: "supply", doing }) }, picture);
    case "text":
      return textTool(tool.doing, { open, send, become: (doing) => become({ type: "text", doing }) });
    case "leave_open":
      return leaveOpenTool({ open, send });
  }
}
