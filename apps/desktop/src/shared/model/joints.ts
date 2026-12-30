import type { Assembly, InstanceId, Joint } from "../contract";

/** Those by which an instance can be repeated: the ones that hold it, or else the ones by which it holds others. */
export function jointsToRepeat({ joints }: Assembly, instance: InstanceId): Joint[] {
  const holding = joints.filter(({ child }) => child.instance === instance);
  return holding.length > 0 ? holding : joints.filter(({ parent }) => parent.instance === instance);
}
