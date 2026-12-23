import type { Drawing, DrawingView, RenderedSheet, ViewId, ViewKind, ViewSide } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { positionOf } from "./axes";

const GAP = 90;

/** The side of a view that a point on the sheet lies at. */
export function sideOf(parent: Vec2, point: Vec2): ViewSide {
  const [x, y] = [point[0] - parent[0], point[1] - parent[1]];
  if (Math.abs(x) >= Math.abs(y)) return x < 0 ? "left" : "right";
  return y < 0 ? "below" : "above";
}

/** Projected views stay in line with their parent and on their side of it. */
export function keepInLine(side: ViewSide, [parentX, parentY]: Vec2, [x, y]: Vec2): Vec2 {
  switch (side) {
    case "left":
      return [Math.min(x, parentX), parentY];
    case "right":
      return [Math.max(x, parentX), parentY];
    case "above":
      return [parentX, Math.max(y, parentY)];
    case "below":
      return [parentX, Math.min(y, parentY)];
  }
}

export function positionBeside(parent: Vec2, side: ViewSide): Vec2 {
  const [x, y] = { left: [-GAP, 0], right: [GAP, 0], above: [0, GAP], below: [0, -GAP] }[side] as Vec2;
  return [parent[0] + x, parent[1] + y];
}

/** Where a view ends up when it is dragged to a point. */
export function movedTo(sheet: RenderedSheet, { kind }: DrawingView, point: Vec2): Vec2 {
  const parent = kind.type === "projected" && positionOf(sheet, kind.parent);
  return parent ? keepInLine(kind.side, parent, point) : point;
}

/** Whether a view moves when another one is moved. Views projected from that one do, sections stay where they are. */
export function movesWith(drawing: Drawing, moved: ViewId, id: ViewId): boolean {
  if (id === moved) return true;
  const kind = drawing.views.find((view) => view.id === id)?.kind;
  return kind?.type === "projected" && movesWith(drawing, moved, kind.parent);
}

/** Where a view belongs once it is of another kind: beside its parent after a change of side, or else where it was. */
export function placeFor(sheet: RenderedSheet | undefined, view: DrawingView, kind: ViewKind): Vec2 {
  const changesSide = view.kind.type === "projected" && kind.type === "projected" && view.kind.side !== kind.side;
  const parent = changesSide && positionOf(sheet, kind.parent);
  return parent ? positionBeside(parent, kind.side) : view.position;
}

export function freeViewName(drawing: Drawing, base: string): string {
  const used = new Set(drawing.views.map(({ name }) => name));
  if (!used.has(base)) return base;
  let number = 2;
  while (used.has(`${base} ${number}`)) number += 1;
  return `${base} ${number}`;
}

/** Sections are lettered in the order they are made. */
export function sectionName(drawing: Drawing): string {
  const used = new Set(drawing.views.map(({ name }) => name));
  const letters = [..."ABCDEFGHJKLMNPRSTUVWXYZ"].map((letter) => `Section ${letter}-${letter}`);
  return letters.find((name) => !used.has(name)) ?? freeViewName(drawing, "Section");
}
