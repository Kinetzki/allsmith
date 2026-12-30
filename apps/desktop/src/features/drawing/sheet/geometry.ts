import type { RenderedView, ViewOutcome } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { textsOf } from "./dimensionText";

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

const PADDING = 4;
const EMPTY_VIEW: Vec2 = [80, 30];

/** The measures of the exports, in millimetres. */
const ARROW_LENGTH = 3;
export const DOT_RADIUS = 0.625;
/** Of the circle around a part number. */
export const NUMBER_RADIUS = 4.5;

export const pathOf = (lines: Vec2[][]): string =>
  lines.map((line) => line.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x} ${y}`).join("")).join("");

export const closedPathOf = (loops: Vec2[][]): string => loops.map((loop) => `${pathOf([loop])}Z`).join("");

export const boxAround = ([x, y]: Vec2, [width, height]: Vec2): Box => ({
  x: x - width / 2,
  y: y - height / 2,
  width,
  height,
});

/** The box around all of the points, which is wider on each side. */
export function surround(points: Vec2[], [wider, higher]: Vec2): Box {
  let [left, bottom, right, top] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, y] of points) {
    left = Math.min(left, x);
    right = Math.max(right, x);
    bottom = Math.min(bottom, y);
    top = Math.max(top, y);
  }
  return { x: left - wider, y: bottom - higher, width: right - left + 2 * wider, height: top - bottom + 2 * higher };
}

/** `direction` is the way that it points, 1 long. */
export function arrowhead([[x, y], [dx, dy]]: [tip: Vec2, direction: Vec2]): Vec2[] {
  const [backX, backY] = [x - dx * ARROW_LENGTH, y - dy * ARROW_LENGTH];
  const half = ARROW_LENGTH / 6;
  return [[x, y], [backX - dy * half, backY + dx * half], [backX + dy * half, backY - dx * half]];
}

/** The arrowhead of a line that ends at `to`. There is none when it has no length. */
export function arrowAt(from: Vec2, to: Vec2): Vec2[][] {
  const length = distance2(from, to);
  return length > 0 ? [arrowhead([to, [(to[0] - from[0]) / length, (to[1] - from[1]) / length]])] : [];
}

export const CUTTING_LABEL = 5;

/** The bottom of what belongs to a view. Its name goes below. Notes can be anywhere, so they do not count. */
export function lowestOf(view: Extract<ViewOutcome, { type: "drawn" }>): number {
  const { visible, hidden, cut_faces, dimensions, cutting_lines, part_numbers } = view;
  const lines = [...visible, ...hidden, ...cut_faces.flat()];
  for (const { outcome } of dimensions) if (outcome.type === "value") lines.push(...outcome.lines);
  const texts = dimensions.flatMap(textsOf).map(({ at }) => at[1]);
  for (const { label, line, ends } of cutting_lines) {
    lines.push(line, ...ends.flatMap(({ shaft, head }) => [shaft, head]));
    if (label !== "") texts.push(...ends.map(({ label_at }) => label_at[1] - CUTTING_LABEL / 2));
  }
  const circles = (part_numbers?.numbers ?? []).flatMap(({ at, leader }) => [
    at[1] - NUMBER_RADIUS,
    ...(leader ? [leader[1][1] - DOT_RADIUS] : []),
  ]);
  return [...texts, ...circles, ...lines.flat().map(([, y]) => y)].reduce((low, y) => Math.min(low, y), Infinity);
}

/** The area a view takes on the sheet, without its dimensions and cutting lines. */
export function boxOf({ outcome, position }: RenderedView): Box {
  const points = outcome.type === "drawn" ? [...outcome.visible, ...outcome.hidden, ...outcome.cut_faces.flat()].flat() : [];
  return points.length === 0 ? boxAround(position, EMPTY_VIEW) : surround(points, [PADDING, PADDING]);
}

export const contains = ({ x, y, width, height }: Box, point: Vec2): boolean =>
  point[0] >= x && point[0] <= x + width && point[1] >= y && point[1] <= y + height;
