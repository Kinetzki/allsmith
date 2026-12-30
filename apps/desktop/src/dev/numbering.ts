import type { Circuit, Component, NewReference, NumberOrder } from "../shared/contract";
import { compareNames } from "../shared/flat/listing";

/** What stands less than this below the first of a row still belongs to it, in millimetres. */
const SAME_LINE = 5.08;

/** What stands in front of the number at the end of a reference. */
export const lettersOf = (reference: string): string => reference.replace(/\d+$/, "");

/** The first one with these letters that no component has. */
export function freeReference(components: Component[], letters: string): string {
  const taken = new Set(components.map(({ reference }) => reference.toLowerCase()));
  for (let number = 1; ; number += 1) {
    const reference = `${letters}${number}`;
    if (!taken.has(reference.toLowerCase())) return reference;
  }
}

/** The references that change when components are numbered in the order in which they are read, page by page. */
export function renumbered(circuit: Circuit, order: NumberOrder, only: string[] | null): NewReference[] {
  const isMeant = ({ id, reference }: Component) => /\d$/.test(reference) && (only === null || only.includes(id));
  const numbered = circuit.components.filter((component) => !isMeant(component));
  const meant = asRead(circuit, order).filter(isMeant);
  const names = meant.map((component) => {
    const to = freeReference(numbered, lettersOf(component.reference));
    numbered.push({ ...component, reference: to });
    return { component: component.id, from: component.reference, to };
  });
  return names.filter(({ from, to }) => from !== to);
}

/** Those that stand on no page come last. */
function asRead({ pages, components }: Circuit, order: NumberOrder): Component[] {
  const read = pages.flatMap(({ id }) => {
    const places = components.flatMap((component) =>
      component.units
        .filter(({ page }) => page === id)
        .map(({ at: [x, y] }) => (order === "rows" ? { component, down: -y, along: x } : { component, down: x, along: -y })),
    );
    return inLines(places).map(({ component }) => component);
  });
  const others = components.toSorted((a, b) => compareNames(a.reference, b.reference));
  return [...new Set([...read, ...others])];
}

function inLines<T extends { down: number; along: number }>(places: T[]): T[] {
  const left = places.toSorted((a, b) => a.down - b.down);
  const lines: T[] = [];
  for (let [first] = left; first; [first] = left) {
    const end = first.down + SAME_LINE;
    const line = left.splice(0, left.filter(({ down }) => down < end).length);
    lines.push(...line.toSorted((a, b) => a.along - b.along));
  }
  return lines;
}
