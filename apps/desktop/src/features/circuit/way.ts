import type { Circuit, ComponentId, NetName, Project } from "../../shared/contract";
import { pinsIn } from "../../shared/flat/pins";
import { backend } from "../../shared/ipc/backend";
import { toFailure } from "../../shared/ipc/failure";
import { showComponent } from "./model/components";
import { requestFor } from "./model/open";
import { openPageOf } from "./pages/openPage";
import { tellOverPage } from "./refusals";

/** Selects a component and turns to it, on whichever page it stands. */
export function turnToComponent(project: Project, circuit: Circuit, id: ComponentId): void {
  const page = openPageOf(circuit);
  if (page) showComponent(project, circuit, page, id);
}

/** Turns to a component that has a pin at this net. */
export async function turnToNet(project: Project, circuit: Circuit, net: NetName): Promise<void> {
  const page = openPageOf(circuit);
  if (!page) return;
  const pins = pinsIn(project, circuit);
  try {
    const nets = await backend.query.nets(requestFor({ circuit, page }), pins.map(({ item }) => item));
    const first = pins[nets.indexOf(net)];
    if (!first) throw new Error(`the circuit has no net ${net} any more`);
    showComponent(project, circuit, page, first.component);
  } catch (cause) {
    tellOverPage(circuit.id, toFailure(cause));
  }
}
