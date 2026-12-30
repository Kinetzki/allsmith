import type { Part, Size } from "../shared/contract";
import { newId } from "../shared/model/ids";
import { rectangle } from "./sample";

/** A part that is a plate, which is all that the stand-in for the geometry kernel can build. */
export function platePart(name: string, [width, depth]: Size, thickness: number): Part {
  const sketch = newId();
  const entities = rectangle(700, width, depth);
  return {
    id: newId(),
    name,
    features: [
      { id: sketch, name: "Sketch 1", kind: { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities, constraints: [] } } },
      {
        id: newId(),
        name: "Plate",
        kind: { type: "extrude", sketch, distance: thickness, direction: "normal", operation: { type: "new_body" } },
      },
    ],
  };
}
