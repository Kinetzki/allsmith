import type { ConstraintRule, EntityId, SketchEdit, SketchGeometry } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { newId } from "../../../shared/model/ids";
import type { Anchor } from "./snapping";

export type DrawingTool = "line" | "arc" | "circle" | "rectangle" | "point";

export interface Drawn {
  edits: SketchEdit[];
  /** Where a chain of lines goes on. */
  next?: Anchor;
}

const LEVEL_TOLERANCE = (3 * Math.PI) / 180;

/** Collects the edits of one drawn shape. All of them become a single change. */
export class Pen {
  readonly edits: SketchEdit[] = [];

  constructor(private readonly construction: boolean) {}

  entity(geometry: SketchGeometry, construction = this.construction): EntityId {
    const id = newId();
    this.edits.push({ type: "add_entity", entity: { id, construction, geometry } });
    return id;
  }

  constrain(rule: ConstraintRule): void {
    this.edits.push({ type: "add_constraint", constraint: { id: newId(), rule } });
  }

  /** Reuses a point that was clicked, so the shapes share it. Other snaps become constraints. */
  point({ at, snap }: Anchor, construction = false): EntityId {
    if (snap?.type === "point") return snap.id;
    const point = this.entity({ type: "point", at }, construction);
    if (snap?.type === "origin") this.constrain({ type: "fixed", point, at: [0, 0] });
    if (snap?.type === "midpoint") this.constrain({ type: "midpoint", point, line: snap.line });
    if (snap?.type === "curve") this.constrain({ type: "point_on", point, curve: snap.id });
    return point;
  }
}

/** Straightens a nearly level or upright line, unless its end already sticks to something. */
export function levelled(start: Vec2, end: Anchor): Anchor & { level?: "horizontal" | "vertical" } {
  if (end.snap) return end;
  const [dx, dy] = [end.at[0] - start[0], end.at[1] - start[1]];
  if (dx === 0 && dy === 0) return end;
  if (Math.abs(Math.atan2(dy, Math.abs(dx))) < LEVEL_TOLERANCE) {
    return { at: [end.at[0], start[1]], snap: null, level: "horizontal" };
  }
  if (Math.abs(Math.atan2(dx, Math.abs(dy))) < LEVEL_TOLERANCE) {
    return { at: [start[0], end.at[1]], snap: null, level: "vertical" };
  }
  return end;
}

export const isSamePlace = (a: Anchor, b: Anchor) =>
  distance2(a.at, b.at) < 1e-6 || (a.snap?.type === "point" && b.snap?.type === "point" && a.snap.id === b.snap.id);

export function drawPoint(at: Anchor, construction: boolean): Drawn | undefined {
  if (at.snap?.type === "point") return undefined;
  const pen = new Pen(construction);
  pen.point(at);
  return { edits: pen.edits };
}

export function drawLine(start: Anchor, clicked: Anchor, construction: boolean): Drawn | undefined {
  const end = levelled(start.at, clicked);
  if (isSamePlace(start, end)) return undefined;
  const pen = new Pen(construction);
  const from = pen.point(start);
  const to = pen.point(end);
  const line = pen.entity({ type: "line", start: from, end: to });
  if (end.level) pen.constrain({ type: end.level, line });
  return { edits: pen.edits, next: { at: end.at, snap: { type: "point", id: to } } };
}

export function drawRectangle(first: Anchor, opposite: Anchor, construction: boolean): Drawn | undefined {
  const [[left, bottom], [right, top]] = [first.at, opposite.at];
  if (Math.abs(right - left) < 1e-6 || Math.abs(top - bottom) < 1e-6) return undefined;
  const pen = new Pen(construction);
  const corners = [
    pen.point(first),
    pen.point({ at: [right, bottom], snap: null }),
    pen.point(opposite),
    pen.point({ at: [left, top], snap: null }),
  ] as const;
  const side = (start: EntityId, end: EntityId, type: "horizontal" | "vertical") => {
    pen.constrain({ type, line: pen.entity({ type: "line", start, end }) });
  };
  side(corners[0], corners[1], "horizontal");
  side(corners[1], corners[2], "vertical");
  side(corners[2], corners[3], "horizontal");
  side(corners[3], corners[0], "vertical");
  return { edits: pen.edits };
}

export function drawCircle(center: Anchor, rim: Anchor, construction: boolean): Drawn | undefined {
  const radius = distance2(center.at, rim.at);
  if (radius < 1e-6) return undefined;
  const pen = new Pen(construction);
  const circle = pen.entity({ type: "circle", center: pen.point(center), radius });
  // A point that only marks where the circle passes through must not become a place to drill.
  if (rim.snap) pen.constrain({ type: "point_on", point: pen.point(rim, true), curve: circle });
  return { edits: pen.edits };
}

/** `turned` is how far the pointer went around the centre. Arcs are stored counter-clockwise. */
export function drawArc(
  center: Anchor,
  start: Anchor,
  clicked: Anchor,
  turned: number,
  construction: boolean,
): Drawn | undefined {
  if (isSamePlace(center, start) || isSamePlace(center, clicked)) return undefined;
  const end = clicked.snap ? clicked : onRadius(center.at, start.at, clicked.at);
  if (isSamePlace(start, end)) return undefined;
  const pen = new Pen(construction);
  const middle = pen.point(center);
  const [first, second] = [pen.point(start), pen.point(end)];
  const [from, to] = turned < 0 ? [second, first] : [first, second];
  pen.entity({ type: "arc", center: middle, start: from, end: to });
  return { edits: pen.edits };
}

export function onRadius(center: Vec2, start: Vec2, towards: Vec2): Anchor {
  const angle = Math.atan2(towards[1] - center[1], towards[0] - center[0]);
  const radius = distance2(center, start);
  return { at: [center[0] + radius * Math.cos(angle), center[1] + radius * Math.sin(angle)], snap: null };
}
