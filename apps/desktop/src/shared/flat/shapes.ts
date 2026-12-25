import type { Shape } from "../contract";
import type { Vec2 } from "../geometry/vector";

/** Points whose box is that of the shape. For an arc that bulges beyond its three points, about. */
export function pointsOf(shape: Shape): Vec2[] {
  switch (shape.type) {
    case "lines":
    case "polygon":
    case "curve":
      return shape.points;
    case "rectangle":
      return [shape.from, shape.to];
    case "circle": {
      const { center, radius } = shape;
      return [
        [center[0] - radius, center[1] - radius],
        [center[0] + radius, center[1] + radius],
      ];
    }
    case "arc":
      return [shape.start, shape.middle, shape.end];
  }
}
