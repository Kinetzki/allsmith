import type { Circuit, Component, ComponentSimulation, Project } from "../../../shared/contract";

/** Those with the same symbol and value that are simulated in another way (A321). A model in doubt is for none of them. */
export function othersAlike({ components }: Circuit, { id, symbol, value, simulation }: Component): Component[] {
  if (!simulation || (simulation.type === "model" && simulation.for_value)) return [];
  const isAlike = (one: Component) => one.id !== id && one.symbol === symbol && one.value.trim() === value.trim();
  const chosen = JSON.stringify(simulation);
  return components.filter((one) => isAlike(one) && JSON.stringify(one.simulation) !== chosen);
}

/** Somebody has said for another component with this symbol which pins of the model are which. */
export const knownPins = ({ circuits }: Project, symbol: string, model: string): ComponentSimulation | undefined =>
  circuits
    .flatMap(({ components }) => components)
    .filter((one) => one.symbol === symbol)
    .flatMap(({ simulation }) => (simulation?.type === "model" && simulation.model === model ? [simulation] : []))[0];
