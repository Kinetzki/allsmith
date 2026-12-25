import type { Board, Project, Shape } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { itemOf } from "./items";
import { onBoard } from "./standing";

/** The point by which something is held that can be moved. Nothing for a component without a place. */
export function placeOfItem(project: Project, board: Board, name: string): Vec2 | undefined {
  const item = itemOf(project, board, name);
  switch (item?.type) {
    case "component":
      return item.placement?.at;
    case "loose":
      return item.loose.at;
    case "caption":
      return onBoard(item.footing, item.text.place.at);
    case "area":
      return item.area.outline[0];
    case "text":
      return item.text.text.place.at;
    case "drawing":
      return placeOfShape(item.drawing.drawing.shape);
    default:
      return undefined;
  }
}

export function placeOfShape(shape: Shape): Vec2 | undefined {
  switch (shape.type) {
    case "circle":
      return shape.center;
    case "rectangle":
      return shape.from;
    case "arc":
      return shape.start;
    default:
      return shape.points[0];
  }
}
