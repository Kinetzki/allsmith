import type { BoxedComponent, Footprint, InstanceId, Project, ShownModel } from "../contract";
import { compareNames } from "../flat/listing";
import { componentOf, nameOnBoard } from "../model/boardComponents";
import { assemblyOf, instanceName } from "../model/lookup";
import type { MadeUpHeight } from "./heights";

export interface NamedBox {
  instance: InstanceId | null;
  /** The name that pictures give it. */
  item: string;
  name: string;
  height: MadeUpHeight;
}

/** Bodies with the same footprint share their height. */
export interface SameFootprint {
  /** Missing when the project has lost it. */
  footprint: Footprint | undefined;
  boxes: NamedBox[];
}

interface SameReason {
  reason: string;
  amount: number;
  kinds: SameFootprint[];
}

/** The simple bodies by what keeps their 3D shapes away. Those that only wait for them come last. */
export function groupBoxes(project: Project, model: ShownModel, boxes: BoxedComponent[]): SameReason[] {
  const assembly = assemblyOf(project, model);
  const areOnSeveral = new Set(boxes.map(({ instance }) => instance)).size > 1;
  const named = boxes.map((box) => {
    const { instance, component: { item, reference }, reason } = box;
    const component = componentOf(project, model, box);
    const name = component ? nameOnBoard(component) : reference;
    const place = assembly && instance && areOnSeveral ? ` on ${instanceName(project, assembly, instance)}` : "";
    return { instance, item, reason, height: box, footprint: component?.footprint, name: `${name}${place}` };
  });
  const reasons = boxes.toSorted((a, b) => Number(a.is_loading) - Number(b.is_loading)).map(({ reason }) => reason);
  return [...new Set(reasons)].map((reason) => {
    const members = named.filter((box) => box.reason === reason).toSorted((a, b) => compareNames(a.name, b.name));
    const footprints = [...new Set(members.map(({ footprint }) => footprint))];
    const kinds = footprints.map((footprint) => ({ footprint, boxes: members.filter((box) => box.footprint === footprint) }));
    return { reason, amount: members.length, kinds };
  });
}
