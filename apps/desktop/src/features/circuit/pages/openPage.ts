import type { Circuit, CircuitId, Page, PageId } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import { clearItems } from "../../../shared/state/itemSelection";

const chosen = createDocumentMemory<PageId>();

/** The page that was chosen last, or the first one when that is gone. */
export function useOpenPage({ id, pages }: Circuit): Page | undefined {
  const page = chosen.useValue(id);
  return pages.find((candidate) => candidate.id === page) ?? pages[0];
}

export function openPage(circuit: CircuitId, page: PageId): void {
  chosen.set(circuit, page);
  clearItems();
}
