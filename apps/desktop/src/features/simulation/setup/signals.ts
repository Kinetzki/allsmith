import type { Load, Place, Signal, Source, Unit } from "../../../shared/contract";
import type { Option } from "../../../shared/ui";
import { formatQuantity, parseQuantity } from "../../../shared/units/quantity";
import { textOf } from "./places";

export const SIGNALS: Option<Signal["type"]>[] = [
  { value: "constant", label: "Constant" },
  { value: "sine", label: "Sine" },
  { value: "pulses", label: "Pulses" },
  { value: "points", label: "List of points" },
];

export const signalOf = ({ gives }: Source): Signal => ("voltage" in gives ? gives.voltage : gives.current);
export const sourceUnit = ({ gives }: Source): Unit => ("voltage" in gives ? "V" : "A");

/** Another course for a source, as high as the one before. It repeats itself a thousand times a second. */
export function signalAs(type: Signal["type"], before: Signal): Signal {
  if (type === before.type) return before;
  const height = heightOf(before);
  switch (type) {
    case "constant":
      return { type, value: height };
    case "sine":
      return { type, offset: 0, amplitude: height, frequency: 1000 };
    case "pulses":
      return { type, low: 0, high: height, delay: 0, rise: null, fall: null, width: 0.0005, period: 0.001 };
    case "points":
      return { type, points: [[0, 0], [0.001, height]] };
  }
}

/** The value that is furthest from 0. */
function heightOf(signal: Signal): number {
  switch (signal.type) {
    case "constant":
      return signal.value;
    case "sine":
      return signal.amplitude;
    case "pulses":
      return signal.high;
    case "points":
      return signal.points.reduce((most, [, value]) => (Math.abs(value) > Math.abs(most) ? value : most), 0);
  }
}

/** Such as `5 V at VCC`. */
export function sourceInWords(source: Source): string {
  const [signal, unit] = [signalOf(source), sourceUnit(source)];
  return `${signalInWords(signal, unit)} ${whereInWords(source)}`;
}

function signalInWords(signal: Signal, unit: Unit): string {
  switch (signal.type) {
    case "constant":
      return formatQuantity(signal.value, unit);
    case "sine":
      return `Sine of ${formatQuantity(signal.frequency, "Hz")}`;
    case "pulses":
      return `Pulses up to ${formatQuantity(signal.high, unit)}`;
    case "points":
      return signal.points.length === 1 ? "1 point" : `${signal.points.length} points`;
  }
}

export function loadInWords(load: Load): string {
  const { draws } = load;
  const amount = "current" in draws ? formatQuantity(draws.current, "A") : formatQuantity(draws.resistance, "Ω");
  return `${amount} ${whereInWords(load)}`;
}

export const whereInWords = ({ plus, minus }: { plus: Place; minus: Place | null }): string =>
  minus ? `between ${textOf(plus)} and ${textOf(minus)}` : `at ${textOf(plus)}`;

type Points = [time: number, value: number][];

/** One point in each line: its time and its value. */
export const pointsAsText = (points: Points, unit: Unit): string =>
  points.map(([time, value]) => `${plainly(time, "s")}, ${plainly(value, unit)}`).join("\n");

const DIGITS = 12;
/** As somebody would type it. */
export const plainly = (value: number, unit: string): string =>
  formatQuantity(value, unit, DIGITS).replace("\u00a0", " ");

/** A time and a value with something between them, as a table copies them as well. */
const POINT = /^(.+?)[\s,;]+([+-]?\.?\d.*)$/;

/** Reads the points, or says what is wrong in which line. */
export function pointsFrom(text: string, unit: Unit): Points | string {
  const points: Points = [];
  for (const [index, line] of text.split("\n").entries()) {
    if (line.trim() === "") continue;
    const point = pointFrom(line.trim(), unit);
    if (typeof point === "string") return `Line ${index + 1}: ${point}`;
    points.push(point);
  }
  return points.length > 0 ? points : EXAMPLE;
}

const EXAMPLE = "Enter a time and a value in each line, such as 1 ms, 5.";

function pointFrom(line: string, unit: Unit): Points[number] | string {
  const [, time, value] = POINT.exec(line) ?? [];
  if (time === undefined || value === undefined) return EXAMPLE;
  const [at, height] = [parseQuantity(time, "s"), parseQuantity(value, unit)];
  if (!at.ok) return at.reason;
  return height.ok ? [at.value, height.value] : height.reason;
}
