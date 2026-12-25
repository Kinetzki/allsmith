import type { Vec2 } from "../geometry/vector";

/** How much around the origin of a symbol or footprint has to be visible to see all these points, and at least `least`. */
export const reachOf = (points: Vec2[], least: number): number =>
  points.reduce((reach, [x, y]) => Math.max(reach, Math.hypot(x, y)), least);
