import type { Vec2 } from "../geometry/vector";

/** To whole nanometres, as the project keeps places. The zero gets rid of -0. */
const tidy = (mm: number): number => Number(mm.toFixed(6)) + 0;

export const sum = (a: Vec2, b: Vec2): Vec2 => [tidy(a[0] + b[0]), tidy(a[1] + b[1])];
export const difference = (a: Vec2, b: Vec2): Vec2 => [tidy(a[0] - b[0]), tidy(a[1] - b[1])];
export const isSamePlace = (a: Vec2, b: Vec2): boolean => a[0] === b[0] && a[1] === b[1];

/** The nearest point of a grid that starts at (0, 0). */
export const snapped = ([x, y]: Vec2, step: number): Vec2 => [
  tidy(Math.round(x / step) * step),
  tidy(Math.round(y / step) * step),
];
