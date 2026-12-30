import type { Board, CopperThickness } from "../contract";
import { trimmed } from "../units/length";

/** What manufacturers sell, in mm, each with its weight in ounces per square foot (A540). */
const SOLD = new Map([
  [0.0175, "½"],
  [0.035, "1"],
  [0.07, "2"],
  [0.0875, "2½"],
  [0.105, "3"],
  [0.1225, "3½"],
  [0.14, "4"],
  [0.1575, "4½"],
]);

/** What a board has that says nothing about it (D123). */
export const USUAL_COPPER: CopperThickness = { outer: 0.035, inner: 0.0175 };

/** How much warmer copper may get when the rules of a board say nothing about it, in kelvin (A792). */
export const USUAL_WARMING = 10;

export const copperOf = ({ copper_thickness }: Pick<Board, "copper_thickness">): CopperThickness =>
  copper_thickness ?? USUAL_COPPER;

/** What the user can choose from, and what the board has now if that is something else. */
export const copperOnOffer = (current: number): number[] =>
  [...new Set([...SOLD.keys(), current])].sort((one, other) => one - other);

/** Such as `35 µm (1 oz)`. A thickness that nobody sells has no weight. */
export function formatCopper(mm: number): string {
  const ounces = SOLD.get(mm);
  return micrometres(mm) + (ounces === undefined ? "" : ` (${ounces}\u00a0oz)`);
}

export const micrometres = (mm: number): string => `${trimmed(mm * 1000, 3)}\u00a0µm`;
