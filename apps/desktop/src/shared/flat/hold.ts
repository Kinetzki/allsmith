import type { Turn } from "../contract";
import type { Vec2 } from "../geometry/vector";
import { difference, sum } from "./grid";

/**
 * How something is held while it follows the pointer: mirrored left to right first, then turned counterclockwise.
 * That is the renderer's order. The project keeps the other one.
 */
export interface Hold {
  degrees: Turn;
  mirrored: boolean;
}

export const UPRIGHT: Hold = { degrees: 0, mirrored: false };

const QUARTERS: Record<Turn, (point: Vec2) => Vec2> = {
  0: ([x, y]) => [x, y],
  90: ([x, y]) => [-y, x],
  180: ([x, y]) => [-x, -y],
  270: ([x, y]) => [y, -x],
};

/** Counterclockwise around (0, 0). */
export const turned = (point: Vec2, turn: Turn): Vec2 => QUARTERS[turn](point);

/** The same by any angle. */
export function turnedBy([x, y]: Vec2, degrees: number): Vec2 {
  const [cos, sin] = [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
  return [x * cos - y * sin, x * sin + y * cos];
}

const toTurn = (degrees: number): Turn => (((degrees % 360) + 360) % 360) as Turn;

/** A quarter further, counterclockwise as it is seen. */
export const turnedOn = ({ degrees, mirrored }: Hold): Hold => ({ degrees: toTurn(degrees + 90), mirrored });

/** Left to right, as it is seen. */
export const flipped = ({ degrees, mirrored }: Hold): Hold => ({ degrees: toTurn(-degrees), mirrored: !mirrored });

/** The turn as the project keeps it, where everything is turned before it is mirrored. */
export const turnOf = ({ degrees, mirrored }: Hold): Turn => (mirrored ? toTurn(-degrees) : degrees);

/** What is left to do with something that is held in one way already, so that it is held in another. */
export const between = (from: Hold, to: Hold): Hold => ({
  degrees: toTurn(from.mirrored === to.mirrored ? to.degrees - from.degrees : to.degrees + from.degrees),
  mirrored: from.mirrored !== to.mirrored,
});

/** Where words run that ran to the right at first. They cannot be mirrored, only turned around. */
export const directionOf = ({ degrees, mirrored }: Hold): Turn => toTurn(degrees + (mirrored ? 180 : 0));

/** Where a point comes to lie when everything is turned and mirrored around another one. */
export function heldAround({ degrees, mirrored }: Hold, around: Vec2, point: Vec2): Vec2 {
  const [x, y] = difference(point, around);
  return sum(around, turned([mirrored ? -x : x, y], degrees));
}
