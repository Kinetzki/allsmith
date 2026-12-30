import type { DisplayUnits } from "../contract";

const MM_PER_INCH = 25.4;

const MM_PER_UNIT = new Map([
  ["mm", 1],
  ["cm", 10],
  ["m", 1000],
  ["mil", MM_PER_INCH / 1000],
  ["mils", MM_PER_INCH / 1000],
  ["in", MM_PER_INCH],
  ["inch", MM_PER_INCH],
  ["inches", MM_PER_INCH],
  ['"', MM_PER_INCH],
  ["ft", 12 * MM_PER_INCH],
  ["'", 12 * MM_PER_INCH],
]);

/** In millimetres, degrees or copies. The session accepts nothing larger either. */
const LARGEST = 1_000_000;

const QUANTITY = /^([+-]?)(?:(\d+)\s+(\d+)\/(\d+)|(\d+)\/(\d+)|(\d+\.?\d*|\.\d+))\s*([a-z"']*)$/i;

export type Parsed = { ok: true; value: number } | { ok: false; reason: string };

const invalid = (reason: string): Parsed => ({ ok: false, reason });

export const withinReach = (value: number): Parsed =>
  Math.abs(value) <= LARGEST ? { ok: true, value } : invalid("That number is too large.");

/** Reads `12`, `12.5 mm`, `1/2 in` or `1 1/2"`. A bare number is in the display unit. */
export function parseLength(text: string, units: DisplayUnits): Parsed {
  const match = QUANTITY.exec(text.trim());
  if (!match) return invalid(explain(text));
  const [, sign, whole, mixedTop, mixedBottom, top, bottom, decimal, unit = ""] = match;
  const scale = unit === "" ? (units === "inches" ? MM_PER_INCH : 1) : MM_PER_UNIT.get(unit.toLowerCase());
  if (scale === undefined) return invalid(`"${unit}" is not a length unit. Use mm or in.`);
  const divisor = Number(mixedBottom ?? bottom);
  if (divisor === 0) return invalid("A fraction cannot be divided by zero.");
  const amount = decimal !== undefined ? Number(decimal) : Number(whole ?? 0) + Number(mixedTop ?? top) / divisor;
  // Without the rounding, 3/4 in would be stored as 19.049999999999997 mm.
  return withinReach(Number(((sign === "-" ? -amount : amount) * scale).toFixed(9)));
}

function explain(text: string): string {
  if (text.trim() === "") return "Enter a length.";
  if (text.includes(",")) return "Use a dot for decimals.";
  return "Enter a length such as 12.5 or 1/2 in.";
}

export const unitSymbol = (units: DisplayUnits) => (units === "inches" ? "in" : "mm");

/** Without the unit. Rounded for reading: 0.001 mm or 0.0001 in. */
export function formatLength(mm: number, units: DisplayUnits): string {
  return units === "inches" ? trimmed(mm / MM_PER_INCH, 4) : trimmed(mm, 3);
}

/** With a space at which no line breaks. */
export const withUnit = (amount: string, unit: string) => `${amount}\u00a0${unit}`;

export const formatLengthWithUnit = (mm: number, units: DisplayUnits) =>
  withUnit(formatLength(mm, units), unitSymbol(units));

/** On a plane or in space. */
export const formatPosition = (point: readonly number[], units: DisplayUnits) =>
  withUnit(point.map((along) => formatLength(along, units)).join(", "), unitSymbol(units));

export function formatArea(mm2: number, units: DisplayUnits): string {
  return units === "inches" ? withUnit(trimmed(mm2 / MM_PER_INCH ** 2, 4), "in²") : withUnit(trimmed(mm2, 2), "mm²");
}

export function formatVolume(mm3: number, units: DisplayUnits): string {
  return units === "inches" ? withUnit(trimmed(mm3 / MM_PER_INCH ** 3, 4), "in³") : withUnit(trimmed(mm3, 2), "mm³");
}

export function trimmed(value: number, digits: number): string {
  const rounded = Number(value.toFixed(digits));
  return String(rounded === 0 ? 0 : rounded);
}
