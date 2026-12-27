import type { FlatTool, Spot } from "../../shared/flat/tool";
import { backend } from "../../shared/ipc/backend";
import { toFailure } from "../../shared/ipc/failure";
import { isSimulationOpen, pointOut } from "../../shared/state/simulationPanel";
import { meantAt } from "./model/extent";
import { type OpenPage, requestFor } from "./model/open";
import { tellOverPage } from "./refusals";

/** While the simulation is open, a click on a net or a pin is also about its curve (A332). */
export function alsoPointing(tool: FlatTool, open: OpenPage): FlatTool {
  const { click } = tool;
  if (!click) return tool;
  return {
    ...tool,
    click: (spot, extend) => {
      click(spot, extend);
      if (isSimulationOpen(open.circuit.id)) void tellWhatIsAt(spot, open);
    },
  };
}

async function tellWhatIsAt(spot: Spot, open: OpenPage): Promise<void> {
  const { circuit } = open;
  const item = meantAt(open, spot);
  const [type, id, ...number] = item?.split(":") ?? [];
  if (item === undefined) return;
  if (type === "pin") {
    const component = circuit.components.find((one) => one.id === id);
    if (component) pointOut({ pin: `${component.reference}.${number.join(":")}` });
  } else if (type === "wire" || type === "label" || type === "supply") {
    try {
      const [net] = await backend.query.nets(requestFor(open), [item]);
      if (net) pointOut({ net });
    } catch (cause) {
      tellOverPage(circuit.id, toFailure(cause));
    }
  }
}
