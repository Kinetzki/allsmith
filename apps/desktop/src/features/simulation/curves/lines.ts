import type { Curve, Recorded, Unit } from "../../../shared/contract";
import { type Axis, measureOf, type Range, type Scale } from "./range";
import type { ShownRun } from "./runs";

/** Without a value the line has a gap. */
export type Point = [place: number, value: number];

/** What the user wants to see the curves of. It keeps its color, whatever else comes and goes. */
export type Picked = Recorded & { color: number };

/** What a line goes through. */
export interface Trace {
  unit: Unit;
  points: Point[];
}

/** A curve as it is drawn. */
export interface Line extends Trace {
  of: Picked;
  /** When there are several. */
  run?: ShownRun;
}

export const withoutColor = ({ color: _, ...of }: Picked): Recorded => of;

export const keyOf = (of: Recorded): string => ("net" in of ? `net ${of.net}` : `current ${of.current}`);

export const nameOf = (of: Recorded): string => ("net" in of ? of.net : `Current into ${of.current}`);

/** One for each run, and over frequency two of each: the gain and the angle. */
export const linesOf = (of: Picked, curves: Curve[], runs: ShownRun[]): Line[] =>
  curves.flatMap((curve) => {
    if (keyOf(curve) !== keyOf(of) || !("points" in curve)) return [];
    const run = runs.find((one) => one.run === curve.run);
    return [{ of, unit: curve.unit, points: curve.points, ...(run && { run }) }];
  });

export const lineKey = ({ of, run }: Line): string => (run ? `${keyOf(of)} ${run.run}` : keyOf(of));

/** Such as `OUT, 10 kΩ`. */
export const lineName = ({ of, run }: Line): string => (run ? `${nameOf(of)}, ${run.name}` : nameOf(of));

/** Those with the same key, in the order in which they come. */
export function groupedBy<T>(items: T[], keyOf: (item: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const item of items) {
    const key = keyOf(item);
    const group = groups.get(key);
    if (group) group.push(item);
    else groups.set(key, [item]);
  }
  return groups;
}

/** A gain so low stands for no signal at all (A344). */
export const isSilent = (unit: Unit, value: number): boolean => unit === "dB" && value <= -400;

/** Behind 180° an angle goes on at -180°. That is no way for the curve to go. */
const isTurn = (unit: Unit, before: number, after: number): boolean => unit === "°" && Math.abs(after - before) > 180;

/** Of the first point that is not before this place. */
function indexAt(points: Point[], place: number): number {
  let [least, most] = [0, points.length];
  while (least < most) {
    const middle = (least + most) >> 1;
    const point = points[middle];
    if (point && point[0] < place) least = middle + 1;
    else most = middle;
  }
  return least;
}

const isThere = (point: Point | undefined): point is Point => point !== undefined && !Number.isNaN(point[1]);

/** What is read where the line is drawn, also between two points. Nothing beyond its ends and in a gap. */
export function valueAt({ points, unit }: Trace, place: number, axis: Axis): number | undefined {
  const index = indexAt(points, place);
  const [before, after] = [points[index - 1], points[index]];
  if (!isThere(after)) return undefined;
  if (after[0] === place) return after[1];
  if (!isThere(before)) return undefined;
  const { of } = measureOf(axis);
  const share = (of(place) - of(before[0])) / (of(after[0]) - of(before[0]));
  if (isTurn(unit, before[1], after[1])) return share < 0.5 ? before[1] : after[1];
  return before[1] + (after[1] - before[1]) * share;
}

/** The points that can be seen, and the next one on either side. */
const seen = (points: Point[], [from, to]: Range): Point[] =>
  points.slice(Math.max(indexAt(points, from) - 1, 0), indexAt(points, to) + 1);

/** The lowest and the highest value in this part. */
export function extremesOf(lines: Trace[], view: Range, axis: Axis): Range | undefined {
  let [lowest, highest] = [Infinity, -Infinity];
  const add = ({ unit }: Trace, value: number | undefined) => {
    if (value === undefined || Number.isNaN(value) || isSilent(unit, value)) return;
    lowest = Math.min(lowest, value);
    highest = Math.max(highest, value);
  };
  for (const line of lines) {
    for (const place of view) add(line, valueAt(line, place, axis));
    for (const [place, value] of seen(line.points, view)) {
      if (place > view[0] && place < view[1]) add(line, value);
    }
  }
  return lowest <= highest ? [lowest, highest] : undefined;
}

/** What is less than this in a gain or an angle is only the noise of the calculation. */
export const noiseIn = (unit: Unit | undefined): number => (unit === "dB" || unit === "°" ? 1e-3 : 0);

/** A line that moves less than this, compared with its value, looks still in numbers as well. */
const STILL = 1e-5;
const MARGIN = 0.06;

/** From where to where the picture goes, with a little room above and below the lines. */
export function heightOf(lines: Trace[], view: Range, axis: Axis): Range {
  const [lowest, highest] = extremesOf(lines, view, axis) ?? [0, 0];
  const largest = Math.max(Math.abs(lowest), Math.abs(highest));
  const noise = noiseIn(lines[0]?.unit);
  const isMoving = highest - lowest > Math.max(largest * STILL, noise);
  const margin = isMoving ? (highest - lowest) * MARGIN : largest > noise ? largest / 2 : 1;
  return [lowest - margin, highest + margin];
}

const inTenths = (pixel: number): number => Math.round(pixel * 10) / 10;

/** For the `d` of an SVG path. */
export function pathOf({ points, unit }: Trace, view: Range, x: Scale, y: Scale): string {
  let path = "";
  let before: number | undefined;
  for (const [place, value] of seen(points, view)) {
    if (Number.isNaN(value)) {
      before = undefined;
      continue;
    }
    const isStart = before === undefined || isTurn(unit, before, value);
    path += `${isStart ? "M" : "L"}${inTenths(x.pixelOf(place))} ${inTenths(y.pixelOf(value))}`;
    before = value;
  }
  return path;
}
