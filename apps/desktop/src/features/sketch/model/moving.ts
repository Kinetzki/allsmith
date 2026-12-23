import type { EntityId, SketchEdit } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import type { Figure, SketchShape } from "./figure";

/** What dragging a shape from one place to another asks of the sketch. The solver has the last word. */
export function moveShape(shape: SketchShape, from: Vec2, to: Vec2, figure: Figure): SketchEdit[] {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const move = (id: EntityId): SketchEdit[] => {
    const point = figure.byId.get(id);
    return point?.type === "point" ? [{ type: "move_point", point: id, to: [point.at[0] + dx, point.at[1] + dy] }] : [];
  };
  switch (shape.type) {
    case "point":
      return [{ type: "move_point", point: shape.id, to }];
    case "line":
      return [shape.start, shape.end].flatMap(move);
    case "arc":
      return [shape.center, ...shape.ends].flatMap(move);
    case "circle":
      return [{ type: "set_circle_radius", circle: shape.id, radius: distance2(shape.middle, to) }];
  }
}
