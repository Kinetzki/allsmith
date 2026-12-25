import type { Board } from "../../../shared/contract";
import type { Answer, FlatTool, Spot } from "../../../shared/flat/tool";
import { copperOf } from "./stack";

type Choose = (layer: string, pointer: Spot | undefined) => Answer | void;
type Key = NonNullable<FlatTool["keys"]>[string];

/** Keys for the copper on the front, on the back, and for the next one in the stack. After the last comes the first. */
export function layerKeys(board: Board, from: string | null, choose: Choose): Record<string, Key> {
  const copper = copperOf(board);
  const to =
    (layer: string | undefined): Key =>
    (pointer) => {
      if (layer) return choose(layer, pointer);
    };
  const at = copper.indexOf(from ?? "");
  const next = to(copper[(at + 1) % copper.length]);
  const previous = to(copper.at(at < 0 ? 0 : at - 1));
  return {
    PageUp: to(copper[0]),
    PageDown: to(copper.at(-1)),
    "+": next,
    // Where the plus is the upper sign of a key.
    "=": next,
    "shift++": next,
    "-": previous,
  };
}
