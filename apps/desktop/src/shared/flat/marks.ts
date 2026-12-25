import type { Vec2 } from "../geometry/vector";
import type { Color, Stroke } from "./tool";

/** From the middle to the sides, in pixels. */
const AIM = 4;

/** A small square that has the same size on the screen at any distance. It shows where the next click goes. */
export function aimAt([x, y]: Vec2, perPixel: number, color: Color): Stroke[] {
  const reach = AIM * perPixel;
  const corners: Vec2[] = [
    [x - reach, y - reach],
    [x + reach, y - reach],
    [x + reach, y + reach],
    [x - reach, y + reach],
  ];
  return corners.map((from, index) => ({ from, to: corners[(index + 1) % corners.length] ?? from, width: 0, color }));
}

/** Two crossed lines like an x, which reach this far to each side. */
export const crossAt = ([x, y]: Vec2, reach: number, width: number, color: Color): Stroke[] => [
  { from: [x - reach, y - reach], to: [x + reach, y + reach], width, color },
  { from: [x - reach, y + reach], to: [x + reach, y - reach], width, color },
];
