import type {
  Series,
  SimulatedPart,
  Swept,
  TestSetup,
  Tolerances,
  Unit,
  Variation,
  Way,
} from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import type { Option } from "../../../shared/ui";
import { parseQuantity } from "../../../shared/units/quantity";
import { plainly, signalOf, sourceUnit } from "./signals";

export type Varied = "nothing" | Variation["type"];

export const VARIED: Option<Varied>[] = [
  { value: "nothing", label: "Nothing" },
  { value: "sweep", label: "One value" },
  { value: "temperatures", label: "Temperature" },
  { value: "tolerances", label: "All within tolerances" },
];

export const SERIES: Option<"range" | "list">[] = [
  { value: "range", label: "Evenly from one to another" },
  { value: "list", label: "A list" },
];

export const WAYS: Option<Way["type"]>[] = [
  { value: "extremes", label: "Extremes" },
  { value: "random", label: "Random" },
];

const USUAL_RUNS = 100;

export const wayAs = (type: Way["type"]): Way =>
  type === "extremes" ? { type } : { type, runs: USUAL_RUNS, starting_number: 0 };

/** Nobody but the user can say how exact the parts are (D81). */
const NO_TOLERANCES: Tolerances = { resistors: null, capacitors: null, inductors: null, sources: null };

/** From the coldest to the hottest that parts for industry stand. */
export const TEMPERATURES: Variation = { type: "temperatures", values: { list: [-40, 25, 85] } };
export const TOLERANCES: Variation = { type: "tolerances", way: wayAs("extremes"), of: NO_TOLERANCES };

/** Something with a value that can be swept (A376). */
export interface Sweepable {
  of: Swept;
  name: string;
  value: number;
  unit: Unit;
}

/** The constant sources, and the parts that are simulated by their value. */
export function sweepables({ sources }: TestSetup, parts: SimulatedPart[]): Sweepable[] {
  const constant = sources.flatMap((source): Sweepable[] => {
    const [signal, { name }] = [signalOf(source), source];
    if (signal.type !== "constant") return [];
    return [{ of: { source: name }, name, value: signal.value, unit: sourceUnit(source) }];
  });
  const byValue = parts.flatMap((part): Sweepable[] => {
    if (part.role !== "value") return [];
    const { reference: name, value, unit } = part;
    return [{ of: { component: name }, name, value, unit }];
  });
  return [...constant, ...byValue.toSorted((a, b) => compareNames(a.name, b.name))];
}

export const sweepOf = ({ of, value }: Sweepable) => ({ type: "sweep" as const, of, values: near(value) });

export const nameOfSwept = (of: Swept): string => ("component" in of ? of.component : of.source);
/** A source can have the name of a component. */
export const keyOfSwept = (of: Swept): string => `${"component" in of ? "component" : "source"} ${nameOfSwept(of)}`;

/** The value itself, and two steps of a tenth to either side. */
const near = (value: number): Series =>
  value === 0
    ? { range: { from: 0, to: 1, count: 5 } }
    : { range: { from: exact(0.8 * value), to: exact(1.2 * value), count: 5 } };

/** Without what a calculation adds in the last digits. */
const exact = (value: number): number => Number(value.toPrecision(12));

/** The same values in the other form, as far as that can say them. */
export function seriesAs(type: "range" | "list", series: Series): Series {
  if (type in series) return series;
  if ("range" in series) {
    const { from, to, count } = series.range;
    const step = (to - from) / Math.max(count - 1, 1);
    return { list: Array.from({ length: count }, (_, index) => exact(from + index * step)) };
  }
  const [from, to] = [Math.min(...series.list), Math.max(...series.list)];
  return from === to ? near(from) : { range: { from, to, count: series.list.length } };
}

export const listAsText = (values: number[], unit: Unit): string =>
  values.map((value) => plainly(value, unit)).join(", ");

/** Reads the values, or says which one cannot be read. */
export function listFrom(text: string, unit: Unit): number[] | string {
  // In many languages 4,7 is a single number, while 4k,7k and 4.7,10 can only be two.
  const unclear = text.match(/(?<![\d.\p{L}])\d+,\d+/u)?.[0];
  if (unclear) return `Put a space after the comma in "${unclear}", or a point if it is a single number.`;
  const values: number[] = [];
  for (const one of text.split(/[,;\n]/)) {
    if (one.trim() === "") continue;
    const value = parseQuantity(one, unit);
    if (!value.ok) return `"${one.trim()}": ${value.reason}`;
    values.push(value.value);
  }
  return values.length > 0 ? values : "Enter at least one value.";
}
