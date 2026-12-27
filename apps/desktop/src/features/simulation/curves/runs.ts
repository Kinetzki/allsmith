import type { Measured, Runs } from "../../../shared/contract";
import { formatQuantity } from "../../../shared/units/quantity";
import { type Axis, axisFor } from "./range";

/** One of several runs of a simulation that can be looked at. */
export interface ShownRun {
  run: number;
  /** What is different in it, such as `10 kΩ`. */
  name: string;
  /** What it is the farthest of. */
  note?: string;
  hasFailed: boolean;
  /** How strongly its curves are drawn, up to 1. */
  strength: number;
}

/** What was varied, with a run for each value. */
export interface SweptValues {
  axis: Axis;
  /** From the lowest value to the highest. */
  places: { run: number; value: number }[];
}

/** With tolerances, the first run is the circuit as it is drawn (A372). */
export const AS_DRAWN = 1;

const WEAKEST = 0.4;

/** All runs of a sweep, and of tolerances those that have kept their curves: the first and the farthest ones (A379). */
export function runsIn({ values, unit, failures }: Runs, measurements: Measured[]): ShownRun[] {
  const failed = new Set(failures.map(({ run }) => run));
  if (!values || !unit) return farthest(measurements).map((one) => ({ ...one, hasFailed: failed.has(one.run) }));
  const order = values.map(({ value }) => value).toSorted((a, b) => a - b);
  return values.map(({ run, value }) => {
    const share = order.length > 1 ? order.indexOf(value) / (order.length - 1) : 1;
    const strength = WEAKEST + (1 - WEAKEST) * share;
    return { run, name: formatQuantity(value, unit), hasFailed: failed.has(run), strength };
  });
}

function farthest(measurements: Measured[]): Omit<ShownRun, "hasFailed">[] {
  const known = new Map<number, string[]>([[AS_DRAWN, []]]);
  for (const measured of measurements) {
    if (!("spread" in measured)) continue;
    const { lowest, highest } = measured.spread;
    if (lowest.run === highest.run) continue;
    known.set(lowest.run, [...(known.get(lowest.run) ?? []), `lowest "${measured.name}"`]);
    known.set(highest.run, [...(known.get(highest.run) ?? []), `highest "${measured.name}"`]);
  }
  return [...known]
    .toSorted(([a], [b]) => a - b)
    .map(([run, notes]) => ({
      run,
      name: run === AS_DRAWN ? "As drawn" : `Run ${run}`,
      strength: run === AS_DRAWN ? 1 : WEAKEST,
      ...(notes.length > 0 && { note: capital(notes.join(", ")) }),
    }));
}

const capital = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);

export function sweptIn({ values, unit }: Runs): SweptValues | undefined {
  if (!values || !unit) return undefined;
  const places = values.map(({ run, value }) => ({ run, value })).toSorted((a, b) => a.value - b.value);
  return { axis: axisFor(unit, places.map(({ value }) => value)), places };
}
