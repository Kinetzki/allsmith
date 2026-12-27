import type { Unit } from "../../../shared/contract";
import { alike, formatQuantity } from "../../../shared/units/quantity";
import { type Axis, isTenfold, type Range, unitOf } from "./range";

export interface Tick {
  at: number;
  label: string;
}

const ROUND = [1, 2, 5, 10];
/** From 1 upwards, where others are usual than for all the rest. */
const ROUND_ABOVE: Partial<Record<Unit, number[]>> = {
  "°": [1, 2, 5, 10, 15, 30, 45, 90, 180],
  dB: [1, 2, 5, 10, 20, 40, 100, 200],
};
/** From one round step to the next, such as from 2 to 5. */
const LARGEST_LEAP = 2.5;
/** What is not exactly on a tick because of the rounding of numbers is meant to be there. */
const ROUNDING = 1e-9;

/**
 * Round places on an axis with their numbers, `most` of them or a few less. There are always two, because a single
 * number does not say how large anything is.
 */
export function ticksOf(axis: Axis, range: Range, most: number): Tick[] {
  const unit = unitOf(axis);
  const room = Math.max(most, 2);
  const tenfolds = isTenfold(axis) ? tenfoldsIn(range, room) : [];
  // Over more than a tenfold, even steps would all come to lie at its end.
  const isLong = range[1] >= 10 * range[0];
  if (tenfolds.length > (isLong ? 1 : 2)) return tenfolds.map((at) => ({ at, label: formatQuantity(at, unit) }));
  const step = stepOf(unit, (range[1] - range[0]) / room);
  const places = multiplesIn(range, step);
  if (places.length > 1) return written(places, step, unit);
  const finer = stepOf(unit, step / LARGEST_LEAP);
  const more = multiplesIn(range, finer);
  const every = more.length > room ? 2 : 1;
  return written(more.filter((_, index) => (more.length - 1 - index) % every === 0), finer, unit);
}

function multiplesIn([from, to]: Range, step: number): number[] {
  const first = Math.ceil(from / step - ROUNDING);
  const count = Math.floor(to / step + ROUNDING) - first + 1;
  return Array.from({ length: Math.max(count, 0) }, (_, index) => (first + index) * step);
}

function written(places: number[], step: number, unit: Unit): Tick[] {
  const write = alike(Math.max(...places.map(Math.abs), 0), step, unit);
  return places.map((at) => ({ at, label: write(at) }));
}

function stepOf(unit: Unit, least: number): number {
  const power = 10 ** Math.floor(Math.log10(least));
  const steps = (least > 1 && ROUND_ABOVE[unit]) || ROUND.map((step) => step * power);
  return steps.find((step) => step >= least * (1 - ROUNDING)) ?? least;
}

const WITHIN_TENFOLD = [[1, 2, 5], [1, 3], [1]];

/** 1, 10, 100 and so on, with others in between where there is room, and only some of them where there is none. */
function tenfoldsIn([from, to]: Range, most: number): number[] {
  const powers = multiplesIn([Math.floor(Math.log10(from)), Math.log10(to)], 1).map((power) => 10 ** power);
  const placesWith = (steps: number[]) =>
    powers
      .flatMap((power) => steps.map((step) => step * power))
      .filter((place) => place >= from * (1 - ROUNDING) && place <= to * (1 + ROUNDING));
  const finest = WITHIN_TENFOLD.map(placesWith).find((places) => places.length <= most);
  if (finest) return finest;
  const tenfolds = placesWith([1]);
  const every = Math.ceil(tenfolds.length / most);
  return tenfolds.filter((_, index) => index % every === 0);
}
