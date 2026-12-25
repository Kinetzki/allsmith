import type { TrackRequest } from "../../../shared/contract";
import type { Spot } from "../../../shared/flat/tool";
import { plainName } from "../layers/names";
import { copperOf } from "../layers/stack";
import type { OpenBoard } from "../model/open";

/** So near to the pointer, in pixels, something counts as lying under it. */
const REACH = 8;

/** Where new copper goes: on the layer on top, or on the front when that one is for something else. */
export function copperLayer({ board, view }: OpenBoard): { layer: string; hint: string } {
  const copper = copperOf(board);
  if (view.top && copper.includes(view.top)) return { layer: view.top, hint: "" };
  const layer = copper[0] ?? "F.Cu";
  return { layer, hint: ` It goes on the ${plainName(layer).toLowerCase()}, because no copper is on top.` };
}

/** What the app is asked about new copper, and on which board. */
export interface Question {
  open: OpenBoard;
  request: TrackRequest;
}

/** The answer can be another one as soon as anything in the project has changed. */
export const isSameQuestion = (a: Question, b: Question): boolean =>
  a.open.project === b.open.project && JSON.stringify(a.request) === JSON.stringify(b.request);

/** What every question about new copper has in common. */
export function requestAt(open: OpenBoard, { at, perPixel }: Spot): TrackRequest {
  const copper = copperOf(open.board);
  return {
    start: null,
    pointer: at,
    layer: copperLayer(open).layer,
    shown: open.view.layers.filter((layer) => copper.includes(layer)),
    next_layer: null,
    width: open.trackWidth,
    bend: "straight",
    grid: open.grid,
    reach: REACH * perPixel,
  };
}
