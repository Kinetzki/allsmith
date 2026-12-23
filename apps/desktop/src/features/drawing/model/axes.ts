import type { RenderedSheet, ViewAxes, ViewId } from "../../../shared/contract";
import { cross, dot, type Vec2, type Vec3 } from "../../../shared/geometry/vector";

export const projectPoint = ({ right, up }: ViewAxes, point: Vec3): Vec2 => [dot(point, right), dot(point, up)];

export const towardViewer = ({ right, up }: ViewAxes): Vec3 => cross(right, up);

/** Undefined while the sheet is drawn, and for a view that lost its parent. */
export const axesOf = (sheet: RenderedSheet | undefined, id: ViewId): ViewAxes | undefined =>
  sheet?.views.find((view) => view.id === id)?.axes ?? undefined;

/** Where a view lies on the sheet. The position saved with a projected view can differ, because it follows its parent. */
export const positionOf = (sheet: RenderedSheet | undefined, id: ViewId): Vec2 | undefined =>
  sheet?.views.find((view) => view.id === id)?.position;

/** Where the model's origin lies on the paper. Undefined for a view that is not drawn. */
export function originOf(sheet: RenderedSheet | undefined, id: ViewId): Vec2 | undefined {
  const outcome = sheet?.views.find((view) => view.id === id)?.outcome;
  return outcome?.type === "drawn" ? outcome.model_origin : undefined;
}
