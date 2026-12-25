import type { Shape } from "../../../shared/contract";
import type { Answer, FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import { EDGE } from "../model/edge";
import type { Figure } from "../model/figures";
import { colorOf } from "../model/looks";
import { LINE } from "../model/marks";
import type { OpenBoard } from "../model/open";
import { type Corners, cornersTool, noCorners } from "./corners";
import { figureTool } from "./figure";
import { markLayer } from "./markLayer";

export type DrawnShape = "line" | Figure["type"];

export interface Drawing extends Corners {
  shape: DrawnShape;
}

export const newDrawingTool = (shape: DrawnShape = "line"): Drawing => ({ ...noCorners(), shape });

/** Draws lines, rectangles and circles on the layer on top. */
export function drawTool(
  state: Drawing,
  open: OpenBoard,
  become: (next: Drawing) => void,
  send: (layer: string, shape: Shape) => Answer,
): FlatTool {
  if (open.view.top === EDGE) return waitingFor("What is drawn on this layer is the edge of the board.");
  const { shape } = state;
  const { layer, hint } = markLayer(open);
  const look = { grid: open.grid, color: colorOf(layer), width: LINE };
  const draw = ({ corners }: Corners) => become({ shape, corners });
  if (shape !== "line") {
    return figureTool(state, draw, { ...look, type: shape, hint, finish: (figure) => send(layer, figure) });
  }
  return cornersTool(state, draw, {
    ...look,
    hint: `Click where the line begins.${hint}`,
    close: (points) => send(layer, { type: "polygon", points }),
    end: (points) => send(layer, { type: "lines", points }),
  });
}
