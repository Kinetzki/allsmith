import type { Shape } from "../../../shared/contract";
import type { Color, Stroke } from "../../../shared/flat/tool";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";

/** Those shapes that two places say everything about. */
export type Figure = Extract<Shape, { type: "rectangle" | "circle" }>;

/** So many straight pieces look like a circle. */
const PIECES = 64;

/** A rectangle between two corners, or a circle around the first place. Nothing when it would have no surface. */
export function figureBetween(type: Figure["type"], from: Vec2, to: Vec2): Figure | undefined {
  if (type === "rectangle") return from[0] === to[0] || from[1] === to[1] ? undefined : { type, from, to };
  const radius = Number(distance2(from, to).toFixed(6));
  return radius > 0 ? { type, center: from, radius } : undefined;
}

/** The lines around it. */
export function strokesAround(figure: Figure, width: number, color: Color): Stroke[] {
  const corners = cornersOf(figure);
  return corners.map((from, index) => ({ from, to: corners[(index + 1) % corners.length] ?? from, width, color }));
}

function cornersOf(figure: Figure): Vec2[] {
  if (figure.type === "rectangle") {
    const { from, to } = figure;
    return [from, [to[0], from[1]], to, [from[0], to[1]]];
  }
  const { center, radius } = figure;
  return Array.from({ length: PIECES }, (_, index) => {
    const angle = (2 * Math.PI * index) / PIECES;
    return [center[0] + radius * Math.cos(angle), center[1] + radius * Math.sin(angle)];
  });
}
