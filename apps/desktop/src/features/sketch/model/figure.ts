import type { EntityId, PartState, Sketch, SketchEntity, SketchGeometry } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";

interface CommonShape {
  id: EntityId;
  isFree: boolean;
  /** It follows an edge of the body, or belongs to a curve that does. Nothing else moves it. */
  isTaken: boolean;
  construction: boolean;
}

export type PointShape = CommonShape & { type: "point"; at: Vec2 };
export type LineShape = CommonShape & { type: "line"; start: EntityId; end: EntityId; from: Vec2; to: Vec2 };
export type RoundShape = CommonShape & {
  type: "arc" | "circle";
  center: EntityId;
  middle: Vec2;
  radius: number;
  /** Radians, counter-clockwise from `startAngle`. A circle turns once. */
  startAngle: number;
  sweep: number;
  /** The points an arc runs between. */
  ends: EntityId[];
};
export type SketchShape = PointShape | LineShape | RoundShape;

/** A sketch as solved: every entity with real coordinates in the sketch plane. */
export interface Figure {
  shapes: SketchShape[];
  byId: Map<EntityId, SketchShape>;
}

const TURN = 2 * Math.PI;

export const positiveAngle = (angle: number) => ((angle % TURN) + TURN) % TURN;

/** The points that a curve is drawn with. */
export function pointsOf(geometry: SketchGeometry): EntityId[] {
  switch (geometry.type) {
    case "point":
      return [];
    case "line":
      return [geometry.start, geometry.end];
    case "circle":
      return [geometry.center];
    case "arc":
      return [geometry.center, geometry.start, geometry.end];
  }
}

export function buildFigure(sketch: Pick<Sketch, "entities">, state: PartState | undefined, feature: string): Figure {
  const solved = state?.sketch_points[feature] ?? {};
  const radii = state?.sketch_radii[feature] ?? {};
  const status = state?.features[feature];
  const free = new Set(status?.type === "ok" ? status.under_constrained : []);
  const drawn = new Map(sketch.entities.map((entity) => [entity.id, entity]));
  const taken = new Set(
    sketch.entities.flatMap(({ id, geometry, follows }) => (follows ? [id, ...pointsOf(geometry)] : [])),
  );

  const position = (id: EntityId): Vec2 => {
    const geometry = drawn.get(id)?.geometry;
    return solved[id] ?? (geometry?.type === "point" ? geometry.at : [0, 0]);
  };

  const build = ({ id, construction, geometry }: SketchEntity): SketchShape => {
    const common = { id, construction, isTaken: taken.has(id) };
    switch (geometry.type) {
      case "point":
        return { type: "point", ...common, at: position(id), isFree: free.has(id) };
      case "line": {
        const { start, end } = geometry;
        const isFree = [id, start, end].some((part) => free.has(part));
        return { type: "line", ...common, start, end, from: position(start), to: position(end), isFree };
      }
      case "circle": {
        const middle = position(geometry.center);
        const isFree = free.has(id) || free.has(geometry.center);
        const radius = radii[id] ?? geometry.radius;
        return {
          type: "circle", ...common, center: geometry.center, middle, radius, startAngle: 0, sweep: TURN, ends: [], isFree,
        };
      }
      case "arc": {
        const { center, start, end } = geometry;
        const [middle, from, to] = [position(center), position(start), position(end)];
        const startAngle = Math.atan2(from[1] - middle[1], from[0] - middle[0]);
        const sweep = positiveAngle(Math.atan2(to[1] - middle[1], to[0] - middle[0]) - startAngle) || TURN;
        const isFree = [id, center, start, end].some((part) => free.has(part));
        return {
          type: "arc", ...common, center, middle, radius: distance2(middle, from), startAngle, sweep, ends: [start, end], isFree,
        };
      }
    }
  };

  const shapes = sketch.entities.map(build);
  return { shapes, byId: new Map(shapes.map((shape) => [shape.id, shape])) };
}

export const pointOnRound = ({ middle, radius }: RoundShape, angle: number): Vec2 => [
  middle[0] + radius * Math.cos(angle),
  middle[1] + radius * Math.sin(angle),
];

/** The foot of the perpendicular, kept within the line. */
export function closestOnLine([px, py]: Vec2, a: Vec2, b: Vec2, isEndless = false): Vec2 {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const lengthSquared = dx * dx + dy * dy;
  if (lengthSquared === 0) return a;
  const along = ((px - a[0]) * dx + (py - a[1]) * dy) / lengthSquared;
  const t = isEndless ? along : Math.min(1, Math.max(0, along));
  return [a[0] + t * dx, a[1] + t * dy];
}

export function closestOnShape(at: Vec2, shape: LineShape | RoundShape): Vec2 {
  if (shape.type === "line") return closestOnLine(at, shape.from, shape.to);
  const angle = Math.atan2(at[1] - shape.middle[1], at[0] - shape.middle[0]);
  const along = positiveAngle(angle - shape.startAngle);
  if (along <= shape.sweep) return pointOnRound(shape, angle);
  const ends = [pointOnRound(shape, shape.startAngle), pointOnRound(shape, shape.startAngle + shape.sweep)] as const;
  return distance2(at, ends[0]) < distance2(at, ends[1]) ? ends[0] : ends[1];
}
