import type { Circuit } from "../shared/contract";
import { compareNames } from "../shared/flat/listing";
import { newId } from "../shared/model/ids";
import { freeReference, lettersOf } from "./numbering";

/**
 * Adds copies of what the picture calls by these names, just where the originals lie, or in the same place on the page
 * that is wished. Returns the names of the copies.
 */
export function copyItems(circuit: Circuit, items: string[], wished: string | undefined): string[] {
  const names: string[] = [];
  const copied = <T extends { id: string }>(type: string, all: T[]): T[] =>
    all
      .filter(({ id }) => items.includes(`${type}:${id}`))
      .map((original) => {
        const copy = { ...structuredClone(original), id: newId() };
        names.push(`${type}:${copy.id}`);
        return copy;
      });
  for (const page of circuit.pages) {
    const target = circuit.pages.find(({ id }) => id === wished) ?? page;
    target.wires.push(...copied("wire", page.wires));
    target.labels.push(...copied("label", page.labels));
    target.supplies.push(...copied("supply", page.supplies));
    target.texts.push(...copied("text", page.texts));
  }
  for (const original of circuit.components.toSorted((a, b) => compareNames(a.reference, b.reference))) {
    const units = original.units.filter(({ unit }) => items.includes(`unit:${original.id}:${unit}`));
    if (units.length === 0) continue;
    const id = newId();
    circuit.components.push({
      ...structuredClone(original),
      id,
      reference: freeReference(circuit.components, lettersOf(original.reference)),
      units: units.map((place) => ({ ...structuredClone(place), page: wished ?? place.page })),
    });
    names.push(...units.map(({ unit }) => `unit:${id}:${unit}`));
  }
  return names;
}
