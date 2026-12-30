import type {
  Assembly,
  Exchanged,
  Instance,
  InstanceId,
  Joint,
  JointFrame,
  JointId,
  Member,
  PartId,
  Project,
  Repeated,
  Repetition,
} from "../shared/contract";
import { add, subtract, type Vec3 } from "../shared/geometry/vector";
import { newId } from "../shared/model/ids";
import { jointsToRepeat } from "../shared/model/joints";
import { boardAt, memberId, partAt } from "../shared/model/members";
import { find } from "./lists";
import { type ShapeInfo, shapeIn, shapesOf } from "./members";
import { refusal } from "./refusal";

type Loading = ReadonlySet<string>;

/** In millimetres. What is no further apart is at the same place. */
const NEAR = 0.01;

const isAt = (a: Vec3, b: Vec3) => Math.hypot(...subtract(a, b)) <= NEAR;
const kindOf = (info: ShapeInfo) => ("surface" in info ? info.surface : info.curve);
const looksLike = (a: ShapeInfo, b: ShapeInfo) => kindOf(a) === kindOf(b) && isAt(a.direction, b.direction);

/** Nothing of a part or board that was deleted. */
const shapesAt = (project: Project, member: Member, loading: Loading): ShapeInfo[] =>
  partAt(project, member) || boardAt(project, member) ? shapesOf(project, member, loading) : [];

const heldAt = ({ at }: JointFrame, shapes: ShapeInfo[]): ShapeInfo | undefined =>
  at.type === "shape" ? shapeIn(shapes, at.shape) : undefined;

/** Why joints hold nothing, for those with a face or edge that is not there. */
export function brokenJointsIn(project: Project, assembly: Assembly, loading: Loading): Record<JointId, string> {
  const isLost = (side: JointFrame) =>
    side.at.type === "shape" && !heldAt(side, shapesAt(project, find(assembly.instances, side.instance), loading));
  const broken = assembly.joints.filter(({ parent, child }) => isLost(parent) || isLost(child));
  return Object.fromEntries(broken.map(({ id }) => [id, "the referenced shape no longer exists"]));
}

/** Puts another part in the place of instances. Faces and edges at the same place take over the joints. */
export function exchange(
  project: Project,
  assembly: Assembly,
  instances: InstanceId[],
  part: PartId,
  loading: Loading,
): Pick<Exchanged, "kept" | "lost"> {
  const fate = new Map<JointId, string | null>();
  for (const id of instances) {
    const instance = find(assembly.instances, id);
    if (memberId(instance) === part) throw refusal("INVALID_ARGS", "part: is the one that is there already", { field: "part" });
    const [before, after] = [shapesAt(project, instance, loading), shapesOf(project, { part }, loading)];
    Object.assign(instance, { part });
    for (const joint of assembly.joints) {
      const side = [joint.parent, joint.child].find((one) => one.instance === id);
      if (!side) continue;
      const lose = (reason: string) => fate.set(joint.id, fate.get(joint.id) ?? reason);
      if (!fate.has(joint.id)) fate.set(joint.id, null);
      if (side.at.type === "origin") continue;
      const { kind } = side.at.shape;
      const old = heldAt(side, before);
      const same = after.filter((info) => old && looksLike(info, old) && isAt(info.origin, old.origin));
      if (!old) lose("it was broken before");
      else if (!same[0]) lose(`the new part has no such ${kind} there`);
      else if (same.length > 1) lose(`the new part has ${same.length} such ${kind}s there, and only one can be meant`);
      else side.at.shape = same[0].reference;
    }
  }
  const told = [...fate];
  return {
    kept: told.flatMap(([joint, reason]) => (reason === null ? [joint] : [])),
    lost: told.flatMap(([joint, reason]) => (reason === null ? [] : [{ joint, reason }])),
  };
}

/** Adds instances like one, each with a joint like its own. Turned instances are taken as if they were not. */
export function repeat(
  project: Project,
  assembly: Assembly,
  { instance, joint: wanted, places, on_every_copy }: Repetition,
  loading: Loading,
): Pick<Repeated, "made" | "taken"> {
  const first = find(assembly.instances, instance);
  const joints = jointsToRepeat(assembly, instance);
  const joint = joints.find(({ id }) => id === (wanted ?? joints[0]?.id));
  if (!joint) throw refusal("INVALID_ARGS", "no joint holds it yet, so nothing tells where else it could be");
  const [own, other] = joint.child.instance === instance ? (["child", "parent"] as const) : (["parent", "child"] as const);
  const { instance: holder, at } = joint[other];
  const [plate, copies] = [find(assembly.instances, holder), assembly.instances.filter((one) => one.id !== holder)];
  const shapes = shapesAt(project, plate, loading);
  const round = heldAt(joint[other], shapes);
  const isEqual = (info: ShapeInfo) =>
    round !== undefined &&
    info.radius !== null &&
    info.radius === round.radius &&
    looksLike(info, round) &&
    Math.abs(info.origin[2] - round.origin[2]) <= NEAR;
  const alike = shapes.filter((info) => info !== round && isEqual(info)).map(({ reference }) => reference);
  const onOne = (places ?? alike).map((shape): JointFrame["at"] => ({ type: "shape", shape }));
  const onOthers = places ? onOne : [at, ...onOne];
  const others = on_every_copy ? copies.filter((copy) => memberId(copy) === memberId(plate)) : [];
  const wishes: JointFrame[] = [
    ...onOne.map((place) => ({ instance: holder, at: place })),
    ...others.flatMap(({ id }) => onOthers.map((place) => ({ instance: id, at: place }))),
  ];
  if (wishes.length === 0) {
    const like = "round, with the same radius and direction, at the same level";
    throw refusal("INVALID_ARGS", `no other place is like this one: ${like}`);
  }

  const placeOf = (frame: JointFrame): Vec3 =>
    add(find(assembly.instances, frame.instance).placement.translation, heldAt(frame, shapes)?.origin ?? [0, 0, 0]);
  const offset = subtract(first.placement.translation, placeOf(joint[other]));
  const same = assembly.instances.filter((one) => memberId(one) === memberId(first));
  const [made, taken]: [InstanceId[], InstanceId[]] = [[], []];
  for (const wish of wishes) {
    const translation = add(placeOf(wish), offset);
    const there = same.find(({ placement }) => isAt(placement.translation, translation));
    if (there) {
      taken.push(there.id);
      continue;
    }
    const added: Instance = { ...first, id: newId(), name: "", grounded: false, placement: { ...first.placement, translation } };
    const next: Joint = { ...joint, id: newId(), name: "", [other]: wish, [own]: { ...joint[own], instance: added.id } };
    assembly.instances.push(added);
    assembly.joints.push(next);
    made.push(added.id);
  }
  if (made.length === 0) throw refusal("INVALID_ARGS", "there is one at every such place already", { taken });
  return { made, taken };
}
