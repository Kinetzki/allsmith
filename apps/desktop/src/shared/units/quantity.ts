import type { Parsed } from "./length";

/** Each a thousand times the one before. */
const PREFIXES = ["f", "p", "n", "µ", "m", "", "k", "M", "G"];
const NO_PREFIX = PREFIXES.indexOf("");
/** The app itself gives no more of a value (A343). */
const DIGITS = 6;
const MOST_DECIMALS = 12;
/** A power of ten is not always met exactly. */
const ROUNDING = 1e-9;

interface Scale {
  /** With its prefix. */
  unit: string;
  factor: number;
}

const WITHOUT_PREFIX = ["dB", "°", "°C", "%"];

/** Nobody speaks of millidegrees, and a thousand seconds are no kilosecond. */
function prefixesOf(unit: string): [first: number, last: number] {
  if (WITHOUT_PREFIX.includes(unit)) return [NO_PREFIX, NO_PREFIX];
  return [0, unit === "s" ? NO_PREFIX : PREFIXES.length - 1];
}

function scaleFor(value: number, unit: string): Scale {
  // Data sheets give no slew rate in V/s.
  if (unit === "V/s") return { unit: "V/µs", factor: 1e6 };
  if (value === 0) return { unit, factor: 1 };
  const [first, last] = prefixesOf(unit);
  const steps = Math.floor(Math.log10(Math.abs(value)) / 3 + ROUNDING);
  const index = Math.min(Math.max(NO_PREFIX + steps, first), last);
  return { unit: (PREFIXES[index] ?? "") + unit, factor: factorOf(index) };
}

const factorOf = (index: number): number => 1000 ** (index - NO_PREFIX);

/** With a space at which no line breaks. */
const inUnit = (amount: string, unit: string): string => amount + (unit === "°" || unit === "" ? "" : "\u00a0") + unit;

/** A measured value with the prefix that suits it, such as `12.3 mV`. */
export function formatQuantity(value: number, unit: string, digits = DIGITS): string {
  const rounded = Number(value.toPrecision(digits));
  const scale = scaleFor(rounded, unit);
  return inUnit(String(Number((rounded / scale.factor).toPrecision(digits))), scale.unit);
}

/**
 * Writes numbers that are compared with each other, such as those along an axis: all with the same prefix, and exact
 * enough to tell apart what lies `step` apart. Without a step there is only one value.
 */
export function alike(largest: number, step: number, unit: string): (value: number) => string {
  const { unit: prefixed, factor } = scaleFor(largest, unit);
  const needed = step > 0 ? -Math.floor(Math.log10(step / factor) + ROUNDING) : 0;
  const decimals = Math.min(Math.max(needed, 0), MOST_DECIMALS);
  return (value) => {
    const amount = (value / factor).toFixed(decimals);
    return inUnit(Number(amount) === 0 ? (0).toFixed(decimals) : amount, prefixed);
  };
}

const PLAIN = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\s*([^\d\s.,]*)$/i;
/** Such as `4k7` or `3V3`, where a letter takes the place of the dot. */
const LETTER_AS_DOT = /^([+-]?\d+)([^\d\s.,+-])(\d+)$/;
/** What stands for a letter that few keyboards have, and the other sign that looks the same. */
const PREFIX_SPELLINGS: Record<string, string> = { u: "µ", "\u03bc": "µ", K: "k" };
const UNIT_SPELLINGS: Record<string, string[]> = {
  Ω: ["Ω", "\u2126", "ohms", "ohm", "R"],
  "°": ["°", "deg"],
  "°C": ["°C", "C"],
};
/** What a slew rate means that is typed like this. A bare number is one as it is shown. */
const SLEW_RATES: Record<string, string> = {
  "": "MV/s",
  "v/ns": "GV/s",
  "v/us": "MV/s",
  "v/µs": "MV/s",
  "v/\u03bcs": "MV/s",
  "v/ms": "kV/s",
};
const EXAMPLES: Record<string, string> = {
  "": "5 or 4.7k",
  V: "3.3 V or 100 mV",
  A: "20 mA or 1.5 A",
  Ω: "330 or 4.7 kΩ",
  F: "100 nF or 10 µF",
  C: "1.8 nC or 500 pC",
  H: "10 µH or 1 mH",
  W: "250 mW or 2 W",
  s: "10 ms or 0.5",
  Hz: "50 or 1 kHz",
  "V/s": "0.6 V/µs or 13",
  dB: "-3 or 20",
  "°": "-90 or 45",
  "°C": "-40 or 85",
  "%": "5 or 0.1",
};
/** More digits than a number has here would only be its rounding. */
const EXACT_DIGITS = 15;

/** Reads `5`, `4.7k`, `4k7` or `100 mV`. A bare number is in the unit itself, except for slew rates. */
export function parseQuantity(text: string, unit: string): Parsed {
  const typed = text.trim();
  const [, whole, letter, rest] = LETTER_AS_DOT.exec(typed) ?? [];
  const [, amount = rest && `${whole}.${rest}`, letters = letter ?? ""] = PLAIN.exec(typed) ?? [];
  const index = amount === undefined ? undefined : prefixIn(letters, unit);
  if (index === undefined) return { ok: false, reason: explain(typed, unit) };
  const value = Number((Number(amount) * factorOf(index)).toPrecision(EXACT_DIGITS));
  return Number.isFinite(value) ? { ok: true, value } : { ok: false, reason: "That number is too large." };
}

/** Which prefix stands in front of the unit, or alone. Nothing when the letters say something else. */
function prefixIn(typed: string, unit: string): number | undefined {
  const letters = (unit === "V/s" && SLEW_RATES[typed.toLowerCase()]) || typed;
  const spelling = (UNIT_SPELLINGS[unit] ?? [unit]).find((one) => letters.toLowerCase().endsWith(one.toLowerCase()));
  const prefix = letters.slice(0, letters.length - (spelling?.length ?? 0));
  const index = PREFIXES.indexOf(PREFIX_SPELLINGS[prefix] ?? prefix);
  const [first, last] = prefixesOf(unit);
  return index >= first && index <= last ? index : undefined;
}

function explain(typed: string, unit: string): string {
  if (typed === "") return "Enter a value.";
  if (typed.includes(",")) return "Use a dot for decimals.";
  return `Enter a value such as ${EXAMPLES[unit] ?? "5"}.`;
}
