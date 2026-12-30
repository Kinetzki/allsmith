import type { Circuit, Component, ComponentId, Page, Project } from "../../../shared/contract";
import type { ListedComponent } from "../../../shared/flat/listing";
import { reachOf } from "../../../shared/flat/reach";
import { showItems } from "../../../shared/state/itemSelection";
import { openPage } from "../pages/openPage";

/** So much is seen around a small symbol or a short net, in millimetres. */
export const LEAST_REACH = 20;

export const listedComponents = ({ components }: Circuit): ListedComponent[] =>
  components.map(({ id, reference, value, units }) => ({
    id,
    reference,
    value,
    obstacle: units.length === 0 ? "It does not stand on any page." : undefined,
  }));

/** The components that units among these items belong to. */
export function componentsAmong({ components }: Circuit, items: string[]): Component[] {
  const ids = new Set(items.flatMap((item) => (item.startsWith("unit:") ? item.split(":")[1] : [])));
  return components.filter(({ id }) => ids.has(id));
}

/** Selects a component and turns to it. When it is not on the open page, the page where it stands is opened. */
export function showComponent({ symbols }: Project, circuit: Circuit, open: Page, id: ComponentId): void {
  const component = circuit.components.find((candidate) => candidate.id === id);
  const place = component?.units.find(({ page }) => page === open.id) ?? component?.units[0];
  if (!component || !place) return;
  if (place.page !== open.id) openPage(circuit.id, place.page);
  const pins = symbols.find((symbol) => symbol.id === component.symbol)?.units[place.unit - 1]?.pins ?? [];
  const radius = reachOf(pins.map(({ at }) => at), LEAST_REACH);
  showItems([`unit:${id}:${place.unit}`], { at: place.at, radius });
}
