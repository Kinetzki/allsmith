import type { RenderedView, ViewOutcome } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { textsOf } from "./dimensionText";

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

const PADDING = 4;
const EMPTY_VIEW: Vec2 = [80, 30];

export const pathOf = (lines: Vec2[][]): string =>
  lines.map((line) => line.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x} ${y}`).join("")).join("");

export const closedPathOf = (loops: Vec2[][]): string => loops.map((loop) => `${pathOf([loop])}Z`).join("");

export const boxAround = ([x, y]: Vec2, [width, height]: Vec2): Box => ({
  x: x - width / 2,
  y: y - height / 2,
  width,
  height,
});

export const CUTTING_LABEL = 5;

/** The bottom of everything drawn in a view, dimensions and cutting lines included. Its name goes below. */
export function lowestOf(view: Extract<ViewOutcome, { type: "drawn" }>): number {
  const { visible, hidden, cut_faces, dimensions, cutting_lines } = view;
  const lines = [...visible, ...hidden, ...cut_faces.flat()];
  for (const { outcome } of dimensions) if (outcome.type === "value") lines.push(...outcome.lines);
  const texts = dimensions.flatMap(textsOf).map(({ at }) => at[1]);
  for (const { label, line, ends } of cutting_lines) {
    lines.push(line, ...ends.flatMap(({ shaft, head }) => [shaft, head]));
    if (label !== "") texts.push(...ends.map(({ label_at }) => label_at[1] - CUTTING_LABEL / 2));
  }
  return [...texts, ...lines.flat().map(([, y]) => y)].reduce((low, y) => Math.min(low, y), Infinity);
}

/** The area a view takes on the sheet, without its dimensions and cutting lines. */
export function boxOf({ outcome, position }: RenderedView): Box {
  const points = outcome.type === "drawn" ? [...outcome.visible, ...outcome.hidden, ...outcome.cut_faces.flat()].flat() : [];
  if (points.length === 0) return boxAround(position, EMPTY_VIEW);
  let [left, bottom, right, top] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, y] of points) {
    left = Math.min(left, x);
    right = Math.max(right, x);
    bottom = Math.min(bottom, y);
    top = Math.max(top, y);
  }
  return {
    x: left - PADDING,
    y: bottom - PADDING,
    width: right - left + 2 * PADDING,
    height: top - bottom + 2 * PADDING,
  };
}

export const contains = ({ x, y, width, height }: Box, point: Vec2): boolean =>
  point[0] >= x && point[0] <= x + width && point[1] >= y && point[1] <= y + height;
