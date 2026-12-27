import type { Calculation, Measurand, Measurement, Reading, Unit } from "../../../shared/contract";
import type { Option } from "../../../shared/ui";
import { formatQuantity } from "../../../shared/units/quantity";
import { whereInWords } from "./signals";

type Kind = Calculation["type"];
export type Measuring = "voltage" | "current" | "power";

export const CALCULATIONS: Option<Kind>[] = [
  { value: "at_rest", label: "At rest" },
  { value: "over_time", label: "Over time" },
  { value: "over_frequency", label: "Over frequency" },
];

/** What can be read from a curve of each calculation. At rest there is only the value. */
export const READINGS: Record<Kind, Option<Reading["type"]>[]> = {
  at_rest: [{ value: "at_rest", label: "Value at rest" }],
  over_time: [
    { value: "highest", label: "Highest value" },
    { value: "lowest", label: "Lowest value" },
    { value: "average", label: "Average" },
    { value: "effective", label: "Effective value" },
    { value: "ripple", label: "Ripple" },
    { value: "at_time", label: "Value at a time" },
    { value: "reached", label: "Time to reach a value" },
    { value: "frequency", label: "Frequency" },
  ],
  over_frequency: [
    { value: "highest_gain", label: "Highest gain" },
    { value: "gain", label: "Gain at a frequency" },
    { value: "angle", label: "Angle at a frequency" },
    { value: "cutoff", label: "Cutoff frequency" },
  ],
};

export const measuringOf = (of: Measurand): Measuring =>
  "voltage" in of ? "voltage" : "current" in of ? "current" : "power";

const UNITS: Record<Measuring, Unit> = { voltage: "V", current: "A", power: "W" };

/** Of what is measured, not of what is read from its curve. */
export const measuredUnit = (of: Measurand): Unit => UNITS[measuringOf(of)];

/** Of the value that a measurement gives, and so of its limits. */
export function valueUnit({ of, value }: Pick<Measurement, "of" | "value">): Unit {
  switch (value.type) {
    case "reached":
      return "s";
    case "frequency":
    case "cutoff":
      return "Hz";
    case "gain":
    case "highest_gain":
      return "dB";
    case "angle":
      return "°";
    default:
      return measuredUnit(of);
  }
}

/** Whether only a part of the time can count for it. */
export const canBePartial = ({ value }: Pick<Measurement, "value">, { type }: Calculation): boolean =>
  type === "over_time" && value.type !== "at_time";

type Limit = number | null | undefined;

/** Such as `At most 20 mA`. Nothing without limits. */
export function limitsInWords(least: Limit, most: Limit, unit: Unit): string | undefined {
  const [from, to] = [least, most].map((limit) => limit != null && formatQuantity(limit, unit));
  if (from && to) return `${from} to ${to}`;
  return from ? `At least ${from}` : to ? `At most ${to}` : undefined;
}

const USUAL_FREQUENCY = 1000;

/** Something that can be read, with numbers that lie within the calculation. */
export function readingAs(type: Reading["type"], calculation: Calculation): Reading {
  const frequency = "from" in calculation ? Math.min(Math.max(USUAL_FREQUENCY, calculation.from), calculation.to) : 0;
  switch (type) {
    case "at_time":
      return { type, time: "duration" in calculation ? calculation.duration : 0 };
    case "reached":
      return { type, level: 1 };
    case "gain":
    case "angle":
      return { type, frequency };
    case "cutoff":
      return { type, towards: "higher_frequencies" };
    default:
      return { type };
  }
}

/** The first that can be read from a calculation. */
export const usualReading = (calculation: Calculation): Reading =>
  readingAs(READINGS[calculation.type][0]?.value ?? "at_rest", calculation);

/** The same measurement with something else changed in it. Limits in another unit mean nothing any more. */
export function remeasured(before: Measurement, change: Partial<Measurement>, others: string[]): Measurement {
  const after = { ...before, ...change };
  if (valueUnit(after) !== valueUnit(before)) Object.assign(after, { at_least: null, at_most: null });
  if (isNamedByItself(before) && change.name === undefined) after.name = distinct(nameFor(after), others);
  return after;
}

/** The measurement as another calculation can give it. */
export function measuredIn(calculation: Calculation, before: Measurement, others: string[]): Measurement {
  if (READINGS[calculation.type].some(({ value }) => value === before.value.type)) return before;
  return remeasured(before, { value: usualReading(calculation), during: null }, others);
}

/** What a measurement is called until somebody gives it another name, such as `Highest voltage at OUT`. */
export function nameFor({ of, value }: Pick<Measurement, "of" | "value">): string {
  const noun = measuringOf(of);
  const where = "voltage" in of ? whereInWords(of.voltage) : "current" in of ? `into ${of.current}` : `of ${of.power}`;
  switch (value.type) {
    case "at_rest":
      return `${capital(noun)} ${where}`;
    case "at_time":
      return `${capital(noun)} ${where} after ${formatQuantity(value.time, "s")}`;
    case "reached":
      return `Time until ${formatQuantity(value.level, measuredUnit(of))} ${where}`;
    case "ripple":
    case "frequency":
      return `${capital(value.type)} of the ${noun} ${where}`;
    case "gain":
    case "angle":
      return `${capital(value.type)} ${where} for ${formatQuantity(value.frequency, "Hz")}`;
    case "highest_gain":
      return `Highest gain ${where}`;
    case "cutoff":
      return `Cutoff frequency ${where}`;
    default:
      return `${capital(value.type)} ${noun} ${where}`;
  }
}

const capital = (word: string): string => word.charAt(0).toUpperCase() + word.slice(1);

/** Nobody has given it a name then, except for a number behind it. */
function isNamedByItself(measurement: Measurement): boolean {
  const own = nameFor(measurement);
  return measurement.name.startsWith(own) && /^( \d+)?$/.test(measurement.name.slice(own.length));
}

/** The name itself, or else with the first number behind it that is free. */
export function distinct(name: string, taken: string[]): string {
  let free = name;
  for (let number = 2; taken.includes(free); number += 1) free = `${name} ${number}`;
  return free;
}
