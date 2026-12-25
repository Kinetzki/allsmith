import type {
  Circuit,
  CircuitSymbol,
  Component,
  Label,
  Page,
  PageText,
  Pin,
  Project,
  Supply,
  SymbolId,
  UnitPlace,
  Wire,
} from "../../../shared/contract";
import type { OpenPage } from "./open";

/** What can be pointed at on a page. */
export type PageItem =
  | { type: "unit"; component: Component; place: UnitPlace }
  | { type: "pin"; component: Component; place: UnitPlace; pin: Pin }
  | { type: "supply"; supply: Supply }
  | { type: "wire"; wire: Wire }
  | { type: "label"; label: Label }
  | { type: "text"; text: PageText };

/** Finds what the picture calls by this name, as long as it stands on the page. */
export function itemOf({ project, circuit, page }: OpenPage, name: string): PageItem | undefined {
  const [type, id, ...rest] = name.split(":");
  const isMeant = (item: { id: string }) => item.id === id;
  switch (type) {
    case "unit": {
      const component = circuit.components.find(isMeant);
      const place = component?.units.find(({ page: other, unit }) => other === page.id && String(unit) === rest[0]);
      return component && place && { type, component, place };
    }
    case "pin": {
      const component = circuit.components.find(isMeant);
      // The number of a pin can contain colons, too.
      return component && pinOn(project, page, component, rest.join(":"));
    }
    case "supply": {
      const supply = page.supplies.find(isMeant);
      return supply && { type, supply };
    }
    case "wire": {
      const wire = page.wires.find(isMeant);
      return wire && { type, wire };
    }
    case "label": {
      const label = page.labels.find(isMeant);
      return label && { type, label };
    }
    case "text": {
      const text = page.texts.find(isMeant);
      return text && { type, text };
    }
    default:
      return undefined;
  }
}

/** Whether nothing stands on the page. */
export const isEmpty = ({ components }: Circuit, { id, wires, labels, supplies, texts }: Page): boolean =>
  [wires, labels, supplies, texts].every((items) => items.length === 0) &&
  !components.some(({ units }) => units.some(({ page }) => page === id));

export const symbolOf = ({ symbols }: Project, id: SymbolId): CircuitSymbol | undefined =>
  symbols.find((symbol) => symbol.id === id);

function pinOn(project: Project, page: Page, component: Component, number: string): PageItem | undefined {
  const symbol = symbolOf(project, component.symbol);
  for (const place of component.units) {
    if (place.page !== page.id) continue;
    const pin = symbol?.units[place.unit - 1]?.pins.find((candidate) => candidate.number === number);
    if (pin) return { type: "pin", component, place, pin };
  }
  return undefined;
}
