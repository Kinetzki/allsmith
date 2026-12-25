import type { BoardText, Command, Shape } from "../../shared/contract";
import type { Answer } from "../../shared/flat/tool";
import { newId } from "../../shared/model/ids";
import { isChanging } from "../../shared/state/session";
import { change } from "./changes";
import { handOver } from "./drawing";
import { draw } from "./model/edits";
import { newLoose } from "./model/loose";
import { newDrawing } from "./model/marks";
import type { OpenBoard } from "./model/open";
import type { Stand } from "./model/standing";
import { type Drawing, type DrawnShape, newDrawingTool } from "./tools/draw";
import type { ChosenFootprint } from "./tools/footprint";

export const addText = ({ board }: OpenBoard, text: BoardText): Answer =>
  change(board.id, [draw({ texts: [text] })], "Add text");

const LABELS: Record<DrawnShape, string> = { line: "Draw line", rectangle: "Draw rectangle", circle: "Draw circle" };

/** Adds what was drawn. The tool stays open for the next one of the same shape. */
export const addDrawing = ({ board }: OpenBoard, doing: Drawing, layer: string, shape: Shape): Answer =>
  handOver({ type: "draw", doing: newDrawingTool(doing.shape) }, () =>
    change(board.id, [draw({ drawings: [newDrawing(layer, shape)] })], LABELS[doing.shape]),
  );

/** Puts a footprint of the library on the board. The project gets a copy of it when it is used for the first time. */
export function addFootprint({ project, board }: OpenBoard, chosen: ChosenFootprint, stand: Stand): Answer | void {
  const known = project.footprints.find(({ source }) => source === chosen.name);
  // The copy could be on its way already.
  if (!known && isChanging()) return;
  const copy = known ?? { ...chosen.footprint, id: newId() };
  const first: Command[] = known ? [] : [{ type: "add_footprint", footprint: copy }];
  return change(board.id, [draw({ loose: [newLoose(copy, stand)] })], "Place footprint", first);
}
