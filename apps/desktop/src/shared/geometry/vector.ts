export type Vec2 = [number, number];
export type Vec3 = [number, number, number];

export const add = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const subtract = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a: Vec3, by: number): Vec3 => [a[0] * by, a[1] * by, a[2] * by];
export const dot = (a: Vec3, b: Vec3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];

export const distance2 = (a: Vec2, b: Vec2): number => Math.hypot(a[0] - b[0], a[1] - b[1]);
export const middle2 = (a: Vec2, b: Vec2): Vec2 => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];

/** The point of a straight line from `from` to `to` that is nearest to another one. */
export function nearestOnLine(point: Vec2, from: Vec2, to: Vec2): Vec2 {
  const way: Vec2 = [to[0] - from[0], to[1] - from[1]];
  const length = way[0] ** 2 + way[1] ** 2;
  const along = length === 0 ? 0 : ((point[0] - from[0]) * way[0] + (point[1] - from[1]) * way[1]) / length;
  const share = Math.min(Math.max(along, 0), 1);
  return [from[0] + way[0] * share, from[1] + way[1] * share];
}

export const distanceToLine = (point: Vec2, from: Vec2, to: Vec2): number =>
  distance2(point, nearestOnLine(point, from, to));
