import type { Circuit, LibraryRef, Project } from "../../../shared/contract";
import { symbolOf } from "./items";

/** A supply symbol of the library with the net that it names. */
export interface SupplyKind {
  symbol: LibraryRef;
  net: string;
}

const USUAL = ["GND", "+5V", "+3V3", "VCC"];

/** The usual ones, and what the circuit uses already. A net has the symbol there that it has in the circuit. */
export function supplyKinds(project: Project, { pages }: Circuit): SupplyKind[] {
  const kinds = new Map(USUAL.map((net): [string, SupplyKind] => [net, { symbol: `power:${net}`, net }]));
  for (const { symbol, net } of pages.flatMap(({ supplies }) => supplies)) {
    const source = symbolOf(project, symbol)?.source;
    if (source) kinds.set(net, { symbol: source, net });
  }
  return [...kinds.values()];
}
