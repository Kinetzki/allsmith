import type { BoardOutline, Feature, PartState, Shape, Sketch, Snapshot } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";

type FollowedSketch = Extract<BoardOutline, { type: "sketch" }>;
type SketchStep = Feature & { kind: { type: "sketch" } };

export const isSketch = (feature: Feature): feature is SketchStep => feature.kind.type === "sketch";

/**
 * The outline in shapes of the board's own, also when the board follows a sketch, whose coordinates are those of the
 * board. Nothing when that sketch is gone or was not built.
 */
export function inOwnShapes(outline: BoardOutline, { project, parts }: Pick<Snapshot, "project" | "parts">): BoardOutline {
  if (outline.type !== "sketch") return outline;
  const { part, sketch } = outline;
  const step = project.parts.find(({ id }) => id === part)?.features.filter(isSketch).find(({ id }) => id === sketch);
  const state = parts[part];
  if (!step || state?.features[sketch]?.type !== "ok") return { type: "none" };
  return { type: "own", shapes: shapesOf(step.kind.sketch, state, sketch) };
}

/** Everything that is drawn, as the constraints hold it. Lines for construction are no edge. */
function shapesOf({ entities }: Sketch, state: PartState, sketch: FollowedSketch["sketch"]): Shape[] {
  const points = state.sketch_points[sketch] ?? {};
  const radii = state.sketch_radii[sketch] ?? {};
  const at = (id: string): Vec2 => points[id] ?? [0, 0];
  return entities.flatMap(({ id, construction, geometry }): Shape[] => {
    if (construction) return [];
    switch (geometry.type) {
      case "point":
        return [];
      case "line":
        return [{ type: "lines", points: [at(geometry.start), at(geometry.end)] }];
      case "circle":
        return [{ type: "circle", center: at(geometry.center), radius: radii[id] ?? geometry.radius }];
      case "arc": {
        const [center, start, end] = [at(geometry.center), at(geometry.start), at(geometry.end)];
        return [{ type: "arc", start, middle: middleOfArc(center, start, end), end }];
      }
    }
  });
}

/** Arcs of a sketch run counterclockwise from their start to their end. */
function middleOfArc(center: Vec2, start: Vec2, end: Vec2): Vec2 {
  const angleOf = ([x, y]: Vec2) => Math.atan2(y - center[1], x - center[0]);
  const from = angleOf(start);
  const to = angleOf(end);
  const angle = (from + (to > from ? to : to + 2 * Math.PI)) / 2;
  const radius = distance2(center, start);
  return [center[0] + radius * Math.cos(angle), center[1] + radius * Math.sin(angle)];
}
