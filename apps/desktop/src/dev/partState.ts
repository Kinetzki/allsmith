import type { FeatureStatus, Part, PartState } from "../shared/contract";
import { sketchPlane } from "./sketchPlane";
import { solidsOf } from "./solids";

/** What the kernel and the constraint solver would say about a part. Known statuses replace the usual ones. */
export function partStateOf(part: Part, statuses: ReadonlyMap<string, FeatureStatus>): PartState {
  const bodies = solidsOf(part).map(({ topology }) => topology);
  const state: PartState = {
    features: {},
    bodies: bodies.map(({ body }) => body),
    sketch_points: {},
    sketch_radii: {},
    sketch_planes: {},
  };
  for (const { id, kind } of part.features) {
    state.features[id] = statuses.get(id) ?? { type: "ok", under_constrained: [] };
    if (kind.type !== "sketch") continue;
    const { entities, constraints } = kind.sketch;
    if (constraints.length === 0 && !statuses.has(id)) {
      state.features[id] = { type: "ok", under_constrained: entities.map((entity) => entity.id) };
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
