import type { FeatureStatus, Part, PartState } from "../shared/contract";
import { sketchPlane } from "./sketchPlane";
import { solidsOf } from "./solids";
import { switchedOff } from "./switchedOff";

/** What the kernel and the constraint solver would say about a part. Known statuses replace the usual ones. */
export function partStateOf(part: Part, statuses: ReadonlyMap<string, FeatureStatus>): PartState {
  const bodies = solidsOf(part).map(({ topology }) => topology);
  const state: PartState = {
    features: {},
    bodies: bodies.map(({ body }) => body),
    sketch_points: {},
    sketch_radii: {},
    sketch_planes: {},
    strays: {},
  };
  const off = switchedOff(part);
  for (const { id, kind } of part.features) {
    const because_of = off.get(id);
    state.features[id] = because_of ? { type: "off", because_of } : (statuses.get(id) ?? { type: "ok", under_constrained: [] });
    if (kind.type !== "sketch" || because_of) continue;
    const { entities, constraints } = kind.sketch;
    if (constraints.length === 0 && !statuses.has(id)) {
      const taken = new Set(entities.flatMap(({ id, geometry, follows }) => (follows ? [id, ...Object.values(geometry)] : [])));
      const free = entities.filter((entity) => !taken.has(entity.id));
      state.features[id] = { type: "ok", under_constrained: free.map((entity) => entity.id) };
    }
    const plane = sketchPlane(kind.sketch.plane, { bodies });
    if (plane) state.sketch_planes[id] = plane;
    state.sketch_points[id] = {};
    state.sketch_radii[id] = {};
    for (const { id: entity, geometry } of entities) {
      if (geometry.type === "point") state.sketch_points[id][entity] = geometry.at;
      if (geometry.type === "circle") state.sketch_radii[id][entity] = geometry.radius;
    }
  }
  return state;
}
