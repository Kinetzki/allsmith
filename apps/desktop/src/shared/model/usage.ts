import type { Component, Project } from "../contract";
import { compareNames } from "../flat/listing";
import type { ProjectItem } from "./projectItems";

export interface Users {
  /** References of components and loose footprints, and what supply symbols stand for. */
  names: string[];
  /** Supply symbols with the same name are only named once. */
  amount: number;
}

const simulationModelOf = ({ simulation }: Component) => (simulation?.type === "model" ? simulation.model : null);

/** What is drawn with a symbol or footprint or simulated with a model, and so follows each correction of it. */
export function usersOf(project: Project, item: ProjectItem): Users {
  const users = referencesWith(project, item);
  const names = [...new Set(users.map((name) => name || "one without a reference"))].toSorted(compareNames);
  return { names, amount: users.length };
}

function referencesWith({ circuits, boards }: Project, { type, id }: ProjectItem): string[] {
  const components = circuits.flatMap((circuit) => circuit.components);
  if (type === "simulation_model") {
    return components.filter((one) => simulationModelOf(one) === id).map(({ reference }) => reference);
  }
  if (type === "symbol") {
    const supplies = circuits.flatMap(({ pages }) => pages.flatMap((page) => page.supplies));
    return [
      ...components.filter(({ symbol }) => symbol === id).map(({ reference }) => reference),
      ...supplies.filter(({ symbol }) => symbol === id).map(({ net }) => net),
    ];
  }
  const loose = boards.flatMap((board) => board.loose);
  return [...components, ...loose].filter(({ footprint }) => footprint === id).map(({ reference }) => reference);
}

/** The ids of all symbols, footprints and simulation models that are used somewhere. */
export function usedParts({ circuits, boards }: Project): Set<string> {
  return new Set([
    ...circuits.flatMap(({ components }) =>
      components.flatMap((one) => [one.symbol, one.footprint, simulationModelOf(one)].filter((id) => id !== null)),
    ),
    ...circuits.flatMap(({ pages }) => pages.flatMap(({ supplies }) => supplies.map(({ symbol }) => symbol))),
    ...boards.flatMap(({ loose }) => loose.map(({ footprint }) => footprint)),
  ]);
}
