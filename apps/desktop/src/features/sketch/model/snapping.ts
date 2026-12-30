import type { EntityId } from "../../../shared/contract";
import { distance2, middle2, type Vec2 } from "../../../shared/geometry/vector";
import { closestOnShape, type Figure, type SketchShape } from "./figure";

type Snap =
  | { type: "point"; id: EntityId }
  | { type: "origin" }
  | { type: "midpoint"; line: EntityId }
  | { type: "curve"; id: EntityId };

/** A position the user clicked and what it stuck to. */
export interface Anchor {
  at: Vec2;
  snap: Snap | null;
}

/** The entity that a snap refers to. The origin is none. */
export function snappedTo(snap: Snap | null): EntityId | undefined {
  if (!snap || snap.type === "origin") return undefined;
  return snap.type === "midpoint" ? snap.line : snap.id;
}

const REACH = { point: 9, origin: 9, midpoint: 7, curve: 6 };

/** Finds what is under the pointer. `perPixel` is the size of one pixel in millimetres. */
export function snap(at: Vec2, figure: Figure, perPixel: number): Anchor {
  const within = (target: Vec2, reach: number) => distance2(at, target) <= reach * perPixel;

  const points = figure.shapes.filter((shape) => shape.type === "point" && within(shape.at, REACH.point));
  const nearest = closest(points, (shape) => (shape.type === "point" ? distance2(at, shape.at) : Infinity));
  if (nearest?.type === "point") return { at: nearest.at, snap: { type: "point", id: nearest.id } };
  if (within([0, 0], REACH.origin)) return { at: [0, 0], snap: { type: "origin" } };

  for (const shape of figure.shapes) {
    if (shape.type !== "line") continue;
    const middle = middle2(shape.from, shape.to);
    if (within(middle, REACH.midpoint)) return { at: middle, snap: { type: "midpoint", line: shape.id } };
  }

  return snapToCurve(at, figure, perPixel);
}

/** The same for what works on a curve wherever it is clicked, also at its end. */
export function snapToCurve(at: Vec2, figure: Figure, perPixel: number): Anchor {
  const curve = curveAt(at, figure, perPixel);
  return curve ? { at: closestOnShape(at, curve), snap: { type: "curve", id: curve.id } } : { at, snap: null };
}

function curveAt(at: Vec2, figure: Figure, perPixel: number) {
  const curves = figure.shapes.filter((shape) => shape.type !== "point");
  const nearest = closest(curves, (curve) => distance2(at, closestOnShape(at, curve)));
  return nearest && distance2(at, closestOnShape(at, nearest)) <= REACH.curve * perPixel ? nearest : undefined;
}

/** The point or curve to select or drag. Points win over the curves that end in them. */
export function shapeAt(at: Vec2, figure: Figure, perPixel: number): SketchShape | undefined {
  const { snap: found } = snap(at, figure, perPixel);
  if (found?.type === "point") return figure.byId.get(found.id);
  return curveAt(at, figure, perPixel);
}

function closest<T>(items: T[], measure: (item: T) => number): T | undefined {
  return items.reduce<T | undefined>(
    (best, item) => (best === undefined || measure(item) < measure(best) ? item : best),
    undefined,
  );
}
