import type { Wire } from "../../../shared/contract";
import { isSamePlace, snapped } from "../../../shared/flat/grid";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { GRID } from "./open";

type Line = Pick<Wire, "from" | "to">;

const NANOMETRES = 1e6;

/** The way from one place to another at right angles, with at most one bend. The first place is left out. */
export function legs(from: Vec2, to: Vec2, isUprightFirst: boolean): Vec2[] {
  if (from[0] === to[0] || from[1] === to[1]) return [to];
  return [isUprightFirst ? [from[0], to[1]] : [to[0], from[1]], to];
}

/** Without places that a wire does not need: repeated ones, and those on the way straight ahead. */
export function straightened(points: Vec2[]): Vec2[] {
  const kept: Vec2[] = [];
  for (const point of points) {
    const [before, last] = [kept.at(-2), kept.at(-1)];
    if (last && isSamePlace(last, point)) continue;
    if (before && last && isOn({ from: before, to: point }, last)) kept.pop();
    kept.push(point);
  }
  return kept;
}

/** Whether a place lies on a wire. As for the app, a nanometre beside it is beside it. */
export function isOn({ from, to }: Line, place: Vec2): boolean {
  const [along, across] = [away(from, to), away(from, place)];
  const isInLine = along[0] * across[1] === along[1] * across[0];
  return isInLine && [0, 1].every((axis) => isBetween(from[axis] ?? 0, to[axis] ?? 0, place[axis] ?? 0));
}

/** The place on a wire that the pointer means: on the grid where that is possible, otherwise the nearer end. */
export function placeOn({ from, to }: Line, pointer: Vec2): Vec2 {
  const [x, y] = snapped(pointer, GRID);
  let place: Vec2 = [x, y];
  if (from[0] === to[0]) place = [from[0], within(from[1], to[1], y)];
  else if (from[1] === to[1]) place = [within(from[0], to[0], x), from[1]];
  if (isOn({ from, to }, place)) return place;
  return distance2(from, pointer) <= distance2(to, pointer) ? from : to;
}

const away = (from: Vec2, to: Vec2): Vec2 => [
  Math.round((to[0] - from[0]) * NANOMETRES),
  Math.round((to[1] - from[1]) * NANOMETRES),
];

const isBetween = (a: number, b: number, value: number) => value >= Math.min(a, b) && value <= Math.max(a, b);
const within = (a: number, b: number, value: number) => Math.min(Math.max(value, Math.min(a, b)), Math.max(a, b));
