import type { Unit } from "../../../shared/contract";

export type Range = [from: number, to: number];

/** What goes along a picture. Every tenfold gets the same room over frequency, and where that is asked for. */
export type Axis = Unit | { tenfold: Unit };

export const unitOf = (axis: Axis): Unit => (typeof axis === "string" ? axis : axis.tenfold);
export const isTenfold = (axis: Axis): boolean => axis === "Hz" || typeof axis !== "string";

/** How far along an axis a place lies. */
interface Measure {
  of(place: number): number;
  placeAt(measure: number): number;
}

const EVEN: Measure = { of: (place) => place, placeAt: (measure) => measure };
const TENFOLD: Measure = { of: Math.log10, placeAt: (measure) => 10 ** measure };

export const measureOf = (axis: Axis): Measure => (isTenfold(axis) ? TENFOLD : EVEN);

/** The axis on which these lie most evenly, so that 1, 10 and 100 do not crowd at one end. */
export function axisFor(unit: Unit, values: number[]): Axis {
  const places = [...new Set(values)].toSorted((a, b) => a - b);
  const isPossible = unit !== "°C" && (places[0] ?? 0) > 0;
  return isPossible && evenness(places.map(TENFOLD.of)) > evenness(places) ? { tenfold: unit } : unit;
}

/** The smallest step from one to the next as a part of the whole way. */
function evenness(places: number[]): number {
  const steps = places.slice(1).map((place, index) => place - (places[index] ?? place));
  return Math.min(...steps) / steps.reduce((whole, step) => whole + step, 0);
}

/** Where the places of an axis lie in the picture. */
export interface Scale {
  pixelOf(place: number): number;
  placeAt(pixel: number): number;
}

export function scaleOf(axis: Axis, [from, to]: Range, [start, end]: Range): Scale {
  const measure = measureOf(axis);
  const first = measure.of(from);
  const perPixel = (measure.of(to) - first) / (end - start);
  return {
    pixelOf: (place) => start + (measure.of(place) - first) / perPixel,
    placeAt: (pixel) => measure.placeAt(first + (pixel - start) * perPixel),
  };
}

/** With more, the numbers along the axis would hardly differ any more. */
const MOST_ZOOM = 1e6;

/** A part of the whole that begins there and is so long, both in the measure of the axis. */
function partOf(axis: Axis, whole: Range, start: number, length: number): Range {
  const { of, placeAt } = measureOf(axis);
  const [first, last] = [of(whole[0]), of(whole[1])];
  if (length >= last - first) return whole;
  const kept = Math.max(length, (last - first) / MOST_ZOOM);
  if (start <= first) return [whole[0], placeAt(first + kept)];
  if (start >= last - kept) return [placeAt(last - kept), whole[1]];
  return [placeAt(start), placeAt(start + kept)];
}

/** Sees `factor` times as close, with `at` at the same place of the picture. */
export function zoomed(axis: Axis, view: Range, whole: Range, factor: number, at: number): Range {
  const { of } = measureOf(axis);
  const [start, end, place] = [of(view[0]), of(view[1]), of(at)];
  return partOf(axis, whole, place - (place - start) / factor, (end - start) / factor);
}

/** Goes on by this share of what is seen, as far as there is any. */
export function moved(axis: Axis, view: Range, whole: Range, share: number): Range {
  const { of } = measureOf(axis);
  const [start, end] = [of(view[0]), of(view[1])];
  return partOf(axis, whole, start + share * (end - start), end - start);
}

/** What was seen of another run may lie beyond the ends of this one. */
export const within = (axis: Axis, view: Range, whole: Range): Range => moved(axis, view, whole, 0);

/** With half as much again on both sides, so that there is something to see when it is moved. */
export function widened(axis: Axis, view: Range, whole: Range): Range {
  const { of } = measureOf(axis);
  const [start, end] = [of(view[0]), of(view[1])];
  return partOf(axis, whole, start - (end - start) / 2, 2 * (end - start));
}

const EDGE = 0.04;

/** From the lowest to the highest, with room for a dot at both ends. A single value gets some as well. */
export function around(axis: Axis, values: number[]): Range {
  const { of, placeAt } = measureOf(axis);
  const [start, end] = [of(Math.min(...values)), of(Math.max(...values))];
  const room = (end - start) * EDGE || Math.abs(start) / 10 || 1;
  return [placeAt(start - room), placeAt(end + room)];
}

/** Whether a part holds all that there is to see of a run. */
export const covers = (part: Range, view: Range, whole: Range): boolean =>
  part[0] <= Math.max(view[0], whole[0]) && Math.min(view[1], whole[1]) <= part[1];

/** How many times as long as the view a part is. */
export function lengthIn(axis: Axis, part: Range, view: Range): number {
  const { of } = measureOf(axis);
  return (of(part[1]) - of(part[0])) / (of(view[1]) - of(view[0]));
}
