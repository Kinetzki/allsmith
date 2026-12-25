import type { Vec2 } from "../geometry/vector";
import { isWithin, sizeOf } from "./ring";

/** Something that a place can belong to although nothing is drawn there, such as a text between its letters. */
export interface Surrounding {
  item: string;
  /** Of the box around it, which can be turned. */
  corners: Vec2[];
}

interface Measured extends Surrounding {
  size: number;
}

/** What there is on a page or board, so that it is not listed again as long as nothing changes. */
const known = new WeakMap<object, Measured[]>();

/** The smallest thing around a place, if it is smaller than `most`. */
export function smallestAround<T extends object>(
  open: T,
  list: (open: T) => Surrounding[],
  place: Vec2,
  most = Infinity,
): string | undefined {
  const all = known.get(open) ?? list(open).map((one) => ({ ...one, size: sizeOf(one.corners) }));
  known.set(open, all);
  let [found, least]: [string | undefined, number] = [undefined, most];
  for (const { item, corners, size } of all) {
    if (size < least && isWithin(corners, place)) [found, least] = [item, size];
  }
  return found;
}
