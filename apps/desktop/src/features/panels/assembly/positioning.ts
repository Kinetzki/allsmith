import type { Assembly, AssemblyState, InstanceId } from "../../../shared/contract";

/**
 * Whether joints decide where an instance stands. Like in the assembly solver, fixed instances
 * stay. In a group without one, the first instance that is on no moving side stays.
 */
export function isPositionedByJoint(
  id: InstanceId,
  { instances, joints }: Assembly,
  state: AssemblyState | undefined,
): boolean {
  const working = joints.filter((joint) => state?.broken_joints[joint.id] === undefined);
  const group = new Set([id]);
  // A set also visits what is added to it on the way.
  for (const reached of group) {
    for (const { parent, child } of working) {
      if (parent.instance === reached) group.add(child.instance);
      if (child.instance === reached) group.add(parent.instance);
    }
  }
  const members = instances.filter((instance) => group.has(instance.id));
  const fixed = members.filter(({ grounded }) => grounded);
  const first = members.find((instance) => working.every(({ child }) => child.instance !== instance.id));
  return fixed.length > 0 ? fixed.every((instance) => instance.id !== id) : first?.id !== id;
}
