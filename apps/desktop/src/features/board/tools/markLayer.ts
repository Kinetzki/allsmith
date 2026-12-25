import { plainName } from "../layers/names";
import { EDGE } from "../model/edge";
import type { OpenBoard } from "../model/open";

const FRONT_PRINT = "F.SilkS";

/** Where a new text or drawing goes, and how to say so. Nothing is written on the edge of the board. */
export function markLayer({ view: { top } }: Pick<OpenBoard, "view">): { layer: string; hint: string } {
  if (top && top !== EDGE) return { layer: top, hint: ` It goes on the ${nameOf(top)}.` };
  const reason = top === EDGE ? "the edge takes none" : "no layer is on top";
  return { layer: FRONT_PRINT, hint: ` It goes on the ${nameOf(FRONT_PRINT)}, because ${reason}.` };
}

const nameOf = (layer: string): string => plainName(layer).toLowerCase();
