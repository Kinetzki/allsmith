import type { Vec2 } from "../geometry/vector";
import { flipped, type Hold, turnedOn } from "./hold";
import type { Answer, FlatTool, Look, Spot } from "./tool";

interface NewThing {
  hint: string;
  hold: Hold;
  become(hold: Hold): void;
  /** What mirrors it, X as on pages if nothing else is said, or `false` for what cannot be mirrored. */
  flipKey?: string | false;
  /** Where it goes when the pointer is there. */
  placeAt(pointer: Spot): Vec2;
  look(at: Vec2, pointer: Spot): Look;
  place(at: Vec2): Answer | void;
  putAway(): void;
}

/** Something new follows the pointer. A click places it, and the next one follows until Escape. */
export const placingTool = ({
  hint,
  hold,
  become,
  flipKey = "x",
  placeAt,
  look,
  place,
  putAway,
}: NewThing): FlatTool => ({
  hint,
  look: (pointer) => (pointer ? look(placeAt(pointer), pointer) : {}),
  // A double click means one of them.
  press: (pointer, isSecond) => (isSecond ? undefined : place(placeAt(pointer))),
  keys: {
    r: () => become(turnedOn(hold)),
    ...(flipKey && { [flipKey]: () => become(flipped(hold)) }),
    Escape: putAway,
  },
});
