import type {
  Caption,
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
  TextPlace,
  UnitPlace,
  Wire,
} from "../../../shared/contract";
import { PLACE_OF } from "../../../shared/model/captions";
import { unitName } from "../../../shared/model/symbolUnits";
import type { OpenPage } from "./open";

/** What can be pointed at on a page. */
export type PageItem =
  | { type: "unit"; component: Component; place: UnitPlace }
  /** The reference or value that a unit shows. The text is seen from the symbol. */
  | { type: "caption"; caption: Caption; component: Component; place: UnitPlace; text: TextPlace }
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
      const place = unitOn(page, component, rest[0]);
      return component && place && { type, component, place };
    }
    case "reference":
    case "value": {
      const component = circuit.components.find(isMeant);
      const place = unitOn(page, component, rest[0]);
      const text = component && place && captionOf(project, component, place, type);
      return text && !text.hidden ? { type: "caption", caption: type, component, place, text } : undefined;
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

const unitOn = ({ id }: Page, component: Component | undefined, number: string | undefined): UnitPlace | undefined =>
  component?.units.find(({ page, unit }) => page === id && String(unit) === number);

/** Where a unit has its reference or value, seen from the symbol, also when it is hidden. */
export const captionOf = (project: Project, { symbol }: Component, place: UnitPlace, caption: Caption): TextPlace | undefined =>
  place[PLACE_OF[caption]] ?? symbolOf(project, symbol)?.[PLACE_OF[caption]];

/** The reference as a unit shows it, such as `U1B`, or `R1` when the symbol has only one. */
export function nameOfUnit(project: Project, { reference, symbol }: Component, unit: number): string {
  const copy = symbolOf(project, symbol);
  return copy && copy.units.length > 1 ? `${reference}${unitName(copy, unit)}` : reference;
}

function pinOn(project: Project, page: Page, component: Component, number: string): PageItem | undefined {
  const symbol = symbolOf(project, component.symbol);
  for (const place of component.units) {
    if (place.page !== page.id) continue;
    const pin = symbol?.units[place.unit - 1]?.pins.find((candidate) => candidate.number === number);
    if (pin) return { type: "pin", component, place, pin };
  }
  return undefined;
}
