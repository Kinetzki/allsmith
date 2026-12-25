import type { Project } from "../contract";
import { compareNames } from "../flat/listing";
import type { ProjectItem } from "./projectItems";

export interface Users {
  /** References of components and loose footprints, and what supply symbols stand for. */
  names: string[];
  /** Supply symbols with the same name are only named once. */
  amount: number;
}

/** What is drawn with a symbol or footprint, and so follows each correction of it. */
export function usersOf({ circuits, boards }: Project, { type, id }: ProjectItem): Users {
  const components = circuits.flatMap((circuit) => circuit.components);
  const supplies = circuits.flatMap(({ pages }) => pages.flatMap((page) => page.supplies));
  const loose = boards.flatMap((board) => board.loose);
  const users =
    type === "symbol"
      ? [
          ...components.filter(({ symbol }) => symbol === id).map(({ reference }) => reference),
          ...supplies.filter(({ symbol }) => symbol === id).map(({ net }) => net),
        ]
      : [...components, ...loose].filter(({ footprint }) => footprint === id).map(({ reference }) => reference);
  const names = [...new Set(users.map((name) => name || "one without a reference"))].toSorted(compareNames);
  return { names, amount: users.length };
}

/** The ids of all symbols and footprints that are used somewhere. */
export function usedParts({ circuits, boards }: Project): Set<string> {
  return new Set([
    ...circuits.flatMap(({ components }) =>
      components.flatMap(({ symbol, footprint }) => (footprint ? [symbol, footprint] : [symbol])),
    ),
    ...circuits.flatMap(({ pages }) => pages.flatMap(({ supplies }) => supplies.map(({ symbol }) => symbol))),
    ...boards.flatMap(({ loose }) => loose.map(({ footprint }) => footprint)),
  ]);
}
