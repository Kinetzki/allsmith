import type { DisplayUnits } from "../contract";
import { type Parsed, trimmed, withUnit } from "./length";

const GRAMS_PER_OUNCE = 28.349523125;

/** What a material weighs is not known any better. */
const DIGITS = 4;

const exactly = (amount: number) => Number(amount.toPrecision(DIGITS));

/** In grams or kilograms, or in ounces or pounds for a project in inches. */
export function formatWeight(grams: number, units: DisplayUnits): string {
  const [amount, unit, inLarge, large] =
    units === "inches" ? [grams / GRAMS_PER_OUNCE, "oz", 16, "lb"] : [grams, "g", 1000, "kg"];
  return exactly(amount) < inLarge
    ? withUnit(String(exactly(amount)), unit)
    : withUnit(String(exactly(amount / inLarge)), large);
}

/** The project has kilograms per cubic metre, and data sheets of plastics have this. */
const PER_G_CM3 = 1000;

/** In kilograms per cubic metre. The session accepts nothing denser either. */
const DENSEST = 25_000;

const DENSITY = /^(\d+\.?\d*|\.\d+)\s*(?:g\/cm(?:³|\^?3))?$/i;

export const formatDensity = (density: number): string => withUnit(trimmed(density / PER_G_CM3, 4), "g/cm³");

/** Reads `1.24` or `1.24 g/cm³`. */
export function parseDensity(text: string): Parsed {
  const [, amount] = DENSITY.exec(text.trim()) ?? [];
  if (amount === undefined) return { ok: false, reason: "Enter a number such as 1.24." };
  // Without the rounding, 1.005 would be stored as 1004.9999999999999.
  const density = Number((Number(amount) * PER_G_CM3).toFixed(6));
  if (density > 0 && density <= DENSEST) return { ok: true, value: density };
  return { ok: false, reason: `Enter a density above 0 and up to ${formatDensity(DENSEST)}.` };
}
