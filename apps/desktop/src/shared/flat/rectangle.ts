import type { Vec2 } from "../geometry/vector";
import { type Box, boxAround } from "./box";
import type { Color, Stroke } from "./tool";

const LINE: Color = [23, 105, 181, 255];
/** In pixels. */
const DASH = 6;
/** More would only be a dotted blur, and the renderer has to draw each of them. */
const MOST_DASHES = 200;

/** What is pulled up from one corner to the other to select things. */
export interface Rectangle {
  box: Box;
  /** Pulled from right to left, it takes whatever it touches, and otherwise only what lies in it completely. */
  isTouching: boolean;
}

export const rectangleOf = (from: Vec2, to: Vec2): Rectangle => ({
  box: boxAround([from, to]) ?? { min: from, max: from },
  isTouching: to[0] < from[0],
});

/** A dashed one takes what it touches. */
export function rectangleStrokes({ box: { min, max }, isTouching }: Rectangle, perPixel: number): Stroke[] {
  const corners: Vec2[] = [min, [max[0], min[1]], max, [min[0], max[1]], min];
  return corners.slice(1).flatMap((to, index) => {
    const from = corners[index] ?? min;
    return isTouching ? dashes(from, to, DASH * perPixel) : [{ from, to, width: 0, color: LINE }];
  });
}

/** Begins and ends with a dash, so that the corners are closed. */
function dashes(from: Vec2, to: Vec2, length: number): Stroke[] {
  const count = Math.min(Math.floor(Math.hypot(to[0] - from[0], to[1] - from[1]) / length), MOST_DASHES) | 1;
  const at = (step: number): Vec2 => [
    from[0] + ((to[0] - from[0]) * step) / count,
    from[1] + ((to[1] - from[1]) * step) / count,
  ];
  return Array.from({ length: (count + 1) / 2 }, (_, index) => ({
    from: at(2 * index),
    to: at(2 * index + 1),
    width: 0,
    color: LINE,
  }));
}
