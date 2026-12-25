import type { Vec2 } from "../geometry/vector";

/** Whether a place lies between these corners. Counts how often a line from it to the right crosses the sides. */
export function isWithin(corners: Vec2[], [x, y]: Vec2): boolean {
  const crossings = corners.filter((from, index) => {
    const to = corners[(index + 1) % corners.length] ?? from;
    if (from[1] > y === to[1] > y) return false;
    return x < from[0] + ((y - from[1]) / (to[1] - from[1])) * (to[0] - from[0]);
  });
  return crossings.length % 2 === 1;
}

/** What the corners enclose, in square millimetres. */
export function sizeOf(corners: Vec2[]): number {
  const twice = corners.reduce((sum, [x, y], index) => {
    const [nextX, nextY] = corners[(index + 1) % corners.length] ?? [x, y];
    return sum + x * nextY - nextX * y;
  }, 0);
  return Math.abs(twice) / 2;
}
