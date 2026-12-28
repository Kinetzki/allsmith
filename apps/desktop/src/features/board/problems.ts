import type { Board, Problem, Project } from "../../shared/contract";
import { showItems } from "../../shared/state/itemSelection";
import { bringToTop, showOpenConnections } from "./layers/choice";
import { layerLabel } from "./layers/names";
import { turnFlat } from "./look/look";
import { itemOf } from "./model/items";

/** So much is seen around a problem, in millimetres. */
const REACH = 5;

/** Where a problem is, in the words of the list of layers. Nothing when it concerns several layers or none. */
export const placeOfProblem = ({ layer }: Problem): string | undefined => (layer === null ? undefined : layerLabel(layer));

/** Shows what is needed to see the problem, selects what breaks the rule, and comes close to it. */
export function showProblem(project: Project, board: Board, { rule, layer, items, at }: Problem): void {
  turnFlat(board.id);
  if (layer !== null) bringToTop(board.id, layer);
  if (rule === "unconnected_items") showOpenConnections(board.id, true);
  const present = items.filter((item) => itemOf(project, board, item) !== undefined);
  showItems(present, { at, radius: REACH, isClose: true });
}
