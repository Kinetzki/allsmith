import { alike, formatQuantity } from "../../../shared/units/quantity";
import { type Axis, isTenfold, type Range, type Scale, scaleOf, unitOf } from "./range";

/** Over time and frequency curves are there at every place, but over swept values only at these. */
const isContinuous = (axis: Axis): boolean => axis === "s" || axis === "Hz";

/** A place on the axis in words, exact enough to tell one pixel of the picture from the next. */
export function placeInWords(place: number, axis: Axis, view: Range, width: number): string {
  if (!isContinuous(axis)) return formatQuantity(place, unitOf(axis));
  const x = scaleOf(axis, view, [0, Math.max(width, 1)]);
  const step = x.placeAt(x.pixelOf(place) + 1) - place;
  return alike(isTenfold(axis) ? place : Math.max(...view.map(Math.abs)), step, unitOf(axis))(place);
}

/** Of a few places, the one that is meant by pointing there. */
export const nearestTo = (places: number[], pixel: number, { pixelOf }: Scale): number | undefined =>
  places.toSorted((a, b) => Math.abs(pixelOf(a) - pixel) - Math.abs(pixelOf(b) - pixel))[0];

/** The next one on this side, or else the last one there is. Without a place, the first one from the other side. */
export function nextTo(places: number[], place: number | undefined, direction: number): number | undefined {
  const [first, last] = [places[0], places.at(-1)];
  if (direction > 0) return place === undefined ? first : (places.find((one) => one > place) ?? last);
  return place === undefined ? last : (places.findLast((one) => one < place) ?? first);
}
