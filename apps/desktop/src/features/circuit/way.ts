import type { Circuit, ComponentId, NetName, Project } from "../../shared/contract";
import { boxAround } from "../../shared/flat/box";
import { distance2, middle2 } from "../../shared/geometry/vector";
import { backend } from "../../shared/ipc/backend";
import { toFailure } from "../../shared/ipc/failure";
import { itemSelection, type Place, showItems } from "../../shared/state/itemSelection";
import { isOpenDocument } from "../../shared/state/workspace";
import { anchorsOf } from "./model/anchors";
import { LEAST_REACH, showComponent } from "./model/components";
import { type OpenPage, requestFor } from "./model/open";
import { standingOn } from "./model/standing";
import { openPage, openPageOf } from "./pages/openPage";
import { tellOverPage } from "./refusals";

/** Selects a component and turns to it, on whichever page it stands. */
export function turnToComponent(project: Project, circuit: Circuit, id: ComponentId): void {
  const page = openPageOf(circuit);
  if (page) showComponent(project, circuit, page, id);
}

/** Selects all that a page shows of a net, and turns to it. When the open page has nothing of it, another one is opened. */
export async function turnToNet(project: Project, circuit: Circuit, net: NetName): Promise<void> {
  const first = openPageOf(circuit);
  const { selected } = itemSelection.get();
  const pages = circuit.pages.toSorted((a, b) => Number(b === first) - Number(a === first));
  try {
    for (const page of pages) {
      const open = { project, circuit, page };
      const items = connectingItems(open);
      const nets = await backend.query.nets(requestFor(open), items);
      if (!isOpenDocument(circuit.id) || itemSelection.get().selected !== selected) return;
      const found = items.filter((_, index) => nets[index] === net);
      if (found.length === 0) continue;
      if (page !== openPageOf(circuit)) openPage(circuit.id, page.id);
      return showItems(found, placeAround(open, found));
    }
    throw new Error(`the circuit has no net ${net} any more`);
  } catch (cause) {
    tellOverPage(circuit.id, toFailure(cause));
  }
}

/** Everything on a page that can belong to a net. */
function connectingItems(open: OpenPage): string[] {
  const { wires, labels } = open.page;
  const pins = standingOn(open).flatMap(({ unit, pinName }) => (unit?.pins ?? []).map(({ number }) => pinName(number)));
  // A supply symbol may have several pins, but has only one name.
  return [...new Set(pins), ...wires.map(({ id }) => `wire:${id}`), ...labels.map(({ id }) => `label:${id}`)];
}

function placeAround(open: OpenPage, items: string[]): Place | null {
  const box = boxAround(items.flatMap((item) => anchorsOf(open, item)));
  if (!box) return null;
  const { min, max } = box;
  return { at: middle2(min, max), radius: Math.max(distance2(min, max) / 2, LEAST_REACH) };
}
