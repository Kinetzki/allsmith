import { useMemo } from "react";

import { IDLE } from "../../shared/flat/selecting";
import type { FlatTool } from "../../shared/flat/tool";
import { useItemSelection } from "../../shared/state/itemSelection";
import { useRoutedBoard } from "../../shared/state/routing";
import { closeArea, findNet } from "./areas";
import { withMovesNoted } from "./connections";
import { closeEdge } from "./drawing";
import { type BoardTool, editor, useEditor } from "./editor";
import { presentOutline } from "./followed";
import { trackerOf, viaPlacerOf } from "./laying";
import { bringToTop } from "./layers/choice";
import { layerKeys } from "./layers/keys";
import { addDrawing, addFootprint, addText } from "./marks";
import { catchesOn } from "./model/catches";
import { EDGE } from "./model/edge";
import { colorOf } from "./model/looks";
import type { OpenBoard } from "./model/open";
import { onlyToSelect, subjectsOf } from "./subjects";
import { areaTool } from "./tools/area";
import { cornersTool } from "./tools/corners";
import { drawTool } from "./tools/draw";
import { footprintTool } from "./tools/footprint";
import { measureTool } from "./tools/measure";
import { selectTool } from "./tools/select";
import { textTool } from "./tools/text";
import { trackTool } from "./tools/track";
import { viaTool } from "./tools/via";

/** What the pointer and the keys do on the open board, by the tool that is chosen. `picture` shows what is placed. */
export function useBoardTool(open: OpenBoard, picture?: Uint8Array): FlatTool {
  const chosen = useEditor((state) => state.tool);
  const selected = useItemSelection((state) => state.selected);
  const isLocked = useRoutedBoard({ type: "board", id: open.board.id }) !== undefined;
  return useMemo(() => {
    const tool = isLocked ? lookingTool(chosen, open) : toolOf(chosen, open, picture);
    return { ...tool, keys: { ...layerKeys(open.board, open.view.top, (layer) => bringToTop(open.board.id, layer)), ...tool.keys } };
  }, [chosen, open, picture, selected, isLocked]);
}

/** Selects, and changes nothing. What was in the user's hands is put back. */
function lookingTool(chosen: BoardTool, open: OpenBoard): FlatTool {
  const doing = chosen.type === "select" && chosen.doing.type === "framing" ? chosen.doing : IDLE;
  return selectTool(doing, (next) => editor.set({ tool: { type: "select", doing: next } }), onlyToSelect(subjectsOf(open)));
}

function toolOf(tool: BoardTool, open: OpenBoard, picture: Uint8Array | undefined): FlatTool {
  const become = (next: BoardTool) => editor.set({ tool: next });
  switch (tool.type) {
    case "select": {
      const selecting = selectTool(tool.doing, (doing) => become({ type: "select", doing }), subjectsOf(open));
      return tool.doing.type === "reshaping" ? selecting : withMovesNoted(selecting);
    }
    case "track":
      return trackTool(tool.doing, open, (doing) => become({ type: "track", doing }), trackerOf(tool.doing).actionsOn(open));
    case "via":
      return viaTool(tool.doing, open, viaPlacerOf(tool.doing).actionsOn(open));
    case "area":
      return areaTool(tool.doing, open, (doing) => become({ type: "area", doing }), {
        findNet: (item) => findNet(open, item),
        close: (corners) => closeArea(open, tool.doing, corners),
      });
    case "footprint":
      return footprintTool(
        tool.doing,
        open,
        (doing) => become({ type: "footprint", doing }),
        (chosen, stand) => addFootprint(open, chosen, stand),
        picture,
      );
    case "text":
      return textTool(tool.doing, open, (doing) => become({ type: "text", doing }), (text) => addText(open, text));
    case "draw":
      return drawTool(tool.doing, open, (doing) => become({ type: "draw", doing }), (layer, shape) =>
        addDrawing(open, tool.doing, layer, shape),
      );
    case "edge":
      return cornersTool(tool.doing, (doing) => become({ type: "edge", doing }), {
        grid: open.grid,
        color: colorOf(EDGE),
        hint: "Click the corners of the board, one after the other.",
        close: (corners) => closeEdge(open, corners),
      });
    case "measure":
      return measureTool(tool.doing, (doing) => become({ type: "measure", doing }), {
        grid: open.grid,
        units: open.project.units,
        places: catchesOn(open, presentOutline(open.board)),
      });
  }
}
