import type { Shape } from "../contract";
import { isSamePlace, sum } from "../flat/grid";
import type { Vec2 } from "../geometry/vector";

/** In millimetres. The app keeps everything on a board this near to the origin. */
const LONGEST_SIDE = 1000;

/** What is wrong with a side of a board, for the field where it is typed. Nothing while there is no number yet. */
export const whyNoSide = (mm: number | undefined): string | undefined =>
  mm === undefined || (mm > 0 && mm <= LONGEST_SIDE) ? undefined : `Must be above 0 and at most ${LONGEST_SIDE} mm.`;

/** What is wrong with the radius of the corners of such a board. */
export function whyNoRadius(radius: number | undefined, width: number | undefined, height: number | undefined) {
  if (radius === undefined) return undefined;
  if (radius < 0) return "Must not be below 0.";
  const largest = Math.min(width ?? Infinity, height ?? Infinity) / 2;
  return radius > largest ? `Must be at most ${largest} mm, half of the shorter side.` : undefined;
}

/** A rectangle with its lower left corner at the origin. */
export function rectangularEdge(width: number, height: number, radius = 0): Shape[] {
  if (radius === 0) return [{ type: "rectangle", from: [0, 0], to: [width, height] }];
  const corners = CORNERS.map(({ side: [right, top], from }) => {
    const center: Vec2 = [right ? width - radius : radius, top ? height - radius : radius];
    const at = (degrees: number) => sum(center, onCircle(radius, from + degrees));
    return { start: at(0), middle: at(45), end: at(90) };
  });
  return corners.flatMap(({ start, middle, end }, index): Shape[] => {
    const next = corners[(index + 1) % corners.length]?.start ?? start;
    const arc: Shape = { type: "arc", start, middle, end };
    return isSamePlace(end, next) ? [arc] : [arc, { type: "lines", points: [end, next] }];
  });
}

/** Counterclockwise from the lower right one, each with the direction in which its arc starts. */
const CORNERS: { side: [right: boolean, top: boolean]; from: number }[] = [
  { side: [true, false], from: -90 },
  { side: [true, true], from: 0 },
  { side: [false, true], from: 90 },
  { side: [false, false], from: 180 },
];

const onCircle = (radius: number, degrees: number): Vec2 => [
  radius * Math.cos((degrees * Math.PI) / 180),
  radius * Math.sin((degrees * Math.PI) / 180),
];
