import type { RenderedSheet, RenderedView, ViewAxes, ViewId } from "../../../shared/contract";
import { cross, dot, type Vec2, type Vec3 } from "../../../shared/geometry/vector";

export const projectPoint = ({ right, up }: ViewAxes, point: Vec3): Vec2 => [dot(point, right), dot(point, up)];

export const towardViewer = ({ right, up }: ViewAxes): Vec3 => cross(right, up);

/** Undefined while the sheet is drawn, and for a view that lost its parent. */
export const axesOf = (sheet: RenderedSheet | undefined, id: ViewId): ViewAxes | undefined =>
  sheet?.views.find((view) => view.id === id)?.axes ?? undefined;

/** Where a view lies on the sheet. The position saved with a projected view can differ, because it follows its parent. */
export const positionOf = (sheet: RenderedSheet | undefined, id: ViewId): Vec2 | undefined =>
  sheet?.views.find((view) => view.id === id)?.position;

type Drawn = Extract<RenderedView["outcome"], { type: "drawn" }>;

function drawnOf(sheet: RenderedSheet | undefined, id: ViewId): Drawn | undefined {
  const outcome = sheet?.views.find((view) => view.id === id)?.outcome;
  return outcome?.type === "drawn" ? outcome : undefined;
}

/** Where the model's origin lies on the paper. Undefined for a view that is not drawn. */
export const originOf = (sheet: RenderedSheet | undefined, id: ViewId): Vec2 | undefined => drawnOf(sheet, id)?.model_origin;

/** Where a view shows points of its model that are given in its own coordinates. */
export const onPaper = (points: Vec2[], origin: Vec2, scale: number): Vec2[] =>
  points.map(([x, y]) => [origin[0] + x * scale, origin[1] + y * scale]);

/** Where a view shows the instances of its assembly. In an exploded view that is not where they stand. */
export const placementsOf = (sheet: RenderedSheet | undefined, id: ViewId): Drawn["placements"] =>
  drawnOf(sheet, id)?.placements ?? {};
