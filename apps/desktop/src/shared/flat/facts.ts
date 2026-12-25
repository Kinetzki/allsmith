import type { Component, Project } from "../contract";
import type { Fact } from "../ui";

export const nameIn = (items: { id: string; name: string }[], id: string): string =>
  items.find((item) => item.id === id)?.name ?? "Missing in this project";

/** What a component is, wherever it is looked at. */
export const componentFacts = ({ symbols, footprints }: Project, component: Component): Fact[] => [
  ["Reference", component.reference],
  ["Value", component.value || "None"],
  ["Symbol", nameIn(symbols, component.symbol)],
  ["Footprint", component.footprint ? nameIn(footprints, component.footprint) : "None chosen"],
];

/** Says what is out of the ordinary, and nothing when all words are missing. */
export function statusFact(...words: (string | false | undefined)[]): Fact[] {
  const said = words.filter(Boolean).join(", ");
  return said ? [["Status", said.charAt(0).toUpperCase() + said.slice(1)]] : [];
}
