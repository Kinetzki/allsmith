import type { CircuitSymbol } from "../contract";

const LETTERS = 26;

/** What a unit of a symbol is called: by its own name, or A, B, … Z, AA as KiCad does it. `unit` counts from 1. */
export const unitName = ({ units }: Pick<CircuitSymbol, "units">, unit: number): string =>
  units[unit - 1]?.name || lettersOf(unit);

const lettersOf = (unit: number): string =>
  unit < 1 ? "" : lettersOf(Math.floor((unit - 1) / LETTERS)) + String.fromCharCode(65 + ((unit - 1) % LETTERS));
