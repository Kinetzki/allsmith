import type { DimensionKind } from "../../../shared/contract";
import { cross } from "../../../shared/geometry/vector";
import { isSameRef } from "../../../shared/state/selection";
import type { ViewEdge } from "./edges";

export type RoundStyle = "diameter" | "radius" | "hole";

const ROUND_KINDS = { diameter: "diameter", radius: "radial", hole: "hole" } as const;

const isParallel = (a: ViewEdge, b: ViewEdge) => Math.hypot(...cross(a.direction, b.direction)) < 1e-5;

export const isSameEdge = (a: ViewEdge, b: ViewEdge) =>
  a.target.instance === b.target.instance && isSameRef(a.target.shape, b.target.shape);

/** The dimension that one or two picked edges call for. */
export function dimensionFor(picks: ViewEdge[], round: RoundStyle): DimensionKind | undefined {
  const [a, b] = picks;
  if (!a) return undefined;
  if (!b) {
    if (a.curve === "line") return { type: "linear", a: a.target, b: null };
    return { type: ROUND_KINDS[round], edge: a.target };
  }
  if (a.curve === "line" && b.curve === "line" && !isParallel(a, b)) return { type: "angle", a: a.target, b: b.target };
  return { type: "linear", a: a.target, b: b.target };
}

export const DIMENSION_NAMES: Record<DimensionKind["type"], string> = {
  linear: "Distance",
  radial: "Radius",
  diameter: "Diameter",
  angle: "Angle",
  hole: "Hole callout",
};

/** A second pick completes a pair, a third starts again, and picking an edge twice drops it. */
export function pickEdge(picks: ViewEdge[], edge: ViewEdge): ViewEdge[] {
  if (picks.some((pick) => isSameEdge(pick, edge))) return picks.filter((pick) => !isSameEdge(pick, edge));
  return picks.length >= 2 ? [edge] : [...picks, edge];
}
