import type { TextPlace, TextStyle } from "../contract";
import type { Vec2 } from "../geometry/vector";
import { boxCorners } from "./box";
import { sum } from "./grid";
import { turnedBy } from "./hold";

/** Of a letter, as a part of its height, on average. */
export const LETTER_WIDTH = 0.9;
const LINE_HEIGHT = 1.6;

/**
 * The corners of the box around a text, about, because only the renderer knows how wide each letter is. On the back of
 * a board, texts are read from behind.
 */
export function cornersOfText(text: string, { at, angle, style }: TextPlace, isFromBehind = false): Vec2[] {
  const lines = text.split("\n");
  const size: Vec2 = [
    Math.max(...lines.map(({ length }) => length)) * style.size[0] * LETTER_WIDTH,
    style.size[1] * (1 + (lines.length - 1) * LINE_HEIGHT),
  ];
  const min: Vec2 = [-size[0] * SHARE_BEFORE[style.horizontal], -size[1] * SHARE_BEFORE[style.vertical]];
  const corners = boxCorners({ min, max: [min[0] + size[0], min[1] + size[1]] });
  return corners.map(([x, y]) => sum(at, turnedBy([isFromBehind ? -x : x, y], angle)));
}

/** Which part of a text lies to the left of its place, or below it. */
const SHARE_BEFORE: Record<TextStyle["horizontal"] | TextStyle["vertical"], number> = {
  left: 0,
  bottom: 0,
  center: 0.5,
  right: 1,
  top: 1,
};
