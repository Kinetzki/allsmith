import type { Color, Stroke } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";

/** The colours that the picture of a page has. */
export const WIRE: Color = [0, 150, 0, 255];
export const NET_NAME: Color = [15, 15, 15, 255];
export const TEXT: Color = [0, 0, 194, 255];
export const UNUSED_PIN: Color = [0, 0, 132, 255];
export const SYMBOL: Color = [132, 0, 0, 255];

/** Of wires and marks, in millimetres. */
export const PEN = 0.1524;
/** From the middle of the cross at a pin that stays open to its sides. */
export const CROSS_REACH = 0.6096;
/** Of the names of nets and of new texts. */
export const LETTER_HEIGHT = 1.27;

/** The lines of a wire that is led through these points. */
export const wireThrough = (points: Vec2[]): Stroke[] =>
  points.slice(1).map((to, index) => ({ from: points[index] ?? to, to, width: PEN, color: WIRE }));
