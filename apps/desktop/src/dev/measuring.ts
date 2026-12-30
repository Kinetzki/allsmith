import type { MeasuredPair, MeasuredThing, ModelRef, Project } from "../shared/contract";
import { add, dot, subtract, type Vec3 } from "../shared/geometry/vector";
import { memberOf } from "../shared/model/members";
import { find } from "./lists";
import { topologyOf } from "./members";
import { refusal } from "./refusal";

interface Place {
  origin: Vec3;
  direction: Vec3;
  isFlat: boolean;
}

/**
 * From the middle of one face or edge to that of the other. Only for parallel planes that face each other is this the
 * smallest distance. Turned instances are taken as if they were not.
 */
export function measuredIn(
  project: Project,
  model: ModelRef,
  things: [MeasuredThing, MeasuredThing],
  loading: ReadonlySet<string>,
): MeasuredPair {
  const [a, b] = [placeOf(project, model, things[0], loading), placeOf(project, model, things[1], loading)];
  const way = subtract(b.origin, a.origin);
  const cosine = Math.min(1, Math.abs(dot(a.direction, b.direction)));
  const areParallelPlanes = a.isFlat && b.isFlat && cosine > 0.999999;
  const distance = areParallelPlanes ? Math.abs(dot(way, a.direction)) : Math.hypot(...way);
  return {
    distance,
    points: [a.origin, b.origin],
    shares_space: false,
    angle: (Math.acos(cosine) * 180) / Math.PI,
    between: areParallelPlanes ? [{ from: "plane", to: "plane", distance }] : [],
    boxes: [],
  };
}

function placeOf(
  project: Project,
  model: ModelRef,
  { instance, shape }: MeasuredThing,
  loading: ReadonlySet<string>,
): Place {
  const standing = model.type === "assembly" ? find(find(project.assemblies, model.id).instances, instance ?? "") : null;
  const bodies = topologyOf(project, standing ? memberOf(standing) : { part: model.id }, loading);
  const shapes = bodies.flatMap(({ faces, edges }) => [...faces, ...edges]);
  const info = shapes.find(({ reference }) => reference.kind === shape?.kind && reference.name === shape.name);
  if (!info) throw refusal("REF_LOST", "the face or edge no longer exists");
  return {
    origin: add(info.origin, standing?.placement.translation ?? [0, 0, 0]),
    direction: info.direction,
    isFlat: "surface" in info && info.surface === "plane",
  };
}
