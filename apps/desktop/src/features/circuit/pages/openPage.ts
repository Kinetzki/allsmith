import type { Circuit, CircuitId, Page, PageId } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import { clearItems } from "../../../shared/state/itemSelection";

const chosen = createDocumentMemory<PageId>();

/** The page that was chosen last, or the first one when that is gone. */
const pageOr = ({ pages }: Circuit, page: PageId | undefined): Page | undefined =>
  pages.find(({ id }) => id === page) ?? pages[0];

export const useOpenPage = (circuit: Circuit): Page | undefined => pageOr(circuit, chosen.useValue(circuit.id));
/** In the active pane. */
export const openPageOf = (circuit: Circuit): Page | undefined => pageOr(circuit, chosen.get(circuit.id));

export function openPage(circuit: CircuitId, page: PageId): void {
  chosen.set(circuit, page);
  clearItems();
}
