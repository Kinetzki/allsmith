import type { Circuit, CircuitSymbol, Project } from "../contract";
import { compareNames } from "./listing";

/** The names of all nets of a circuit that have one, each once and in order. */
export function netNames(project: Project, { pages, components }: Circuit): string[] {
  const used = new Set(components.map(({ symbol }) => symbol));
  const pins = project.symbols.filter(({ id }) => used.has(id)).flatMap(pinsOf);
  const marks = new Set(project.symbols.filter(isMark).map(({ id }) => id));
  const names = [
    ...pages.flatMap(({ labels }) => labels.map(({ net }) => net)),
    ...pages.flatMap(({ supplies }) => supplies.flatMap(({ net, symbol }) => (marks.has(symbol) ? [] : [net]))),
    ...components.flatMap(({ pins }) => Object.values(pins).flatMap((use) => (use.type === "net" ? [use.net] : []))),
    // A hidden supply pin belongs to the net of its name (A121).
    ...pins.flatMap(({ hidden, kind, name }) => (hidden && kind === "power_input" && name.trim() ? [name] : [])),
  ];
  return [...new Set(names)].toSorted(compareNames);
}

const pinsOf = ({ units }: CircuitSymbol) => units.flatMap(({ pins }) => pins);

/** A mark such as PWR_FLAG stands like a supply symbol, but names no net (A122). */
export const isMark = (symbol: CircuitSymbol | undefined): boolean =>
  symbol !== undefined && pinsOf(symbol)[0]?.kind !== "power_input";
