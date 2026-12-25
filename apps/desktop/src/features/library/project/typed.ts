import type { DisplayUnits, Size } from "../../../shared/contract";
import { formatLength, parseLength } from "../../../shared/units/length";

type Read<T> = { ok: true; value: T } | { ok: false; reason: string };

/** Such as `0.8`, or `1 × 0.6` for a slot, or nothing without a hole. */
export const holeText = (hole: Size | null, units: DisplayUnits): string =>
  [...new Set(hole?.map((side) => formatLength(side, units)))].join(" × ");

export function readHole(text: string, units: DisplayUnits): Read<Size | null> {
  if (text.trim() === "") return { ok: true, value: null };
  const sides = text.split(/[x×*]/i).map((side) => parseLength(side, units));
  const [width, height = width] = sides;
  if (sides.length > 2 || !width || !height) return { ok: false, reason: "Enter a diameter, or two lengths for a slot, such as 1 x 0.6." };
  if (!width.ok) return width;
  return height.ok ? { ok: true, value: [width.value, height.value] } : height;
}
