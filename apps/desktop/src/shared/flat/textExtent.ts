import type { TextPlace, TextStyle } from "../contract";
import type { Vec2 } from "../geometry/vector";
import { type Box, boxAround } from "./box";
import { sum } from "./grid";

/** Of a letter, as a part of its height, on average. */
export const LETTER_WIDTH = 0.9;
const LINE_HEIGHT = 1.6;

/** The box around a text, about, because only the renderer knows how wide each letter is. */
export function extentOfText(text: string, { at, angle, style }: TextPlace): Box | undefined {
  const lines = text.split("\n");
  const size: Vec2 = [
    Math.max(...lines.map(({ length }) => length)) * style.size[0] * LETTER_WIDTH,
    style.size[1] * (1 + (lines.length - 1) * LINE_HEIGHT),
  ];
  const left = -size[0] * SHARE_BEFORE[style.horizontal];
  const bottom = -size[1] * SHARE_BEFORE[style.vertical];
  const [cos, sin] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
  const corners: Vec2[] = [left, left + size[0]].flatMap((x) =>
    [bottom, bottom + size[1]].map((y): Vec2 => [x * cos - y * sin, x * sin + y * cos]),
  );
  return boxAround(corners.map((corner) => sum(at, corner)));
}

/** Which part of a text lies to the left of its place, or below it. */
const SHARE_BEFORE: Record<TextStyle["horizontal"] | TextStyle["vertical"], number> = {
  left: 0,
  bottom: 0,
  center: 0.5,
  right: 1,
  top: 1,
};
