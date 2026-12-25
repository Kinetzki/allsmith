import type { Vec2 } from "../geometry/vector";

/** Upright, with its lower left and its upper right corner. */
export interface Box {
  min: Vec2;
  max: Vec2;
}

/** The smallest one around some points. Nothing around none. */
export function boxAround(points: Vec2[]): Box | undefined {
  if (points.length === 0) return undefined;
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)];
  return { min: [Math.min(...xs), Math.min(...ys)], max: [Math.max(...xs), Math.max(...ys)] };
}

export const grown = ({ min, max }: Box, by: number): Box => ({
  min: [min[0] - by, min[1] - by],
  max: [max[0] + by, max[1] + by],
});

/** Counterclockwise from the lower left one. */
export const boxCorners = ({ min, max }: Box): Vec2[] => [min, [max[0], min[1]], max, [min[0], max[1]]];

export const areaOf = ({ min, max }: Box): number => (max[0] - min[0]) * (max[1] - min[1]);

export const isInside = (inner: Box, outer: Box): boolean =>
  inner.min[0] >= outer.min[0] && inner.min[1] >= outer.min[1] && inner.max[0] <= outer.max[0] && inner.max[1] <= outer.max[1];

export const isTouching = (a: Box, b: Box): boolean =>
  a.min[0] <= b.max[0] && b.min[0] <= a.max[0] && a.min[1] <= b.max[1] && b.min[1] <= a.max[1];

/** Whether a straight line passes through a box, or ends in it. */
export function isCrossing(from: Vec2, to: Vec2, { min, max }: Box): boolean {
  let [enters, leaves] = [0, 1];
  for (const axis of [0, 1] as const) {
    const [start, way] = [from[axis], to[axis] - from[axis]];
    if (way === 0) {
      if (start < min[axis] || start > max[axis]) return false;
      continue;
    }
    const [first, second] = [(min[axis] - start) / way, (max[axis] - start) / way];
    enters = Math.max(enters, Math.min(first, second));
    leaves = Math.min(leaves, Math.max(first, second));
  }
  return enters <= leaves;
}
