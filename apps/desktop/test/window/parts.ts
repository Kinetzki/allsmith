import { randomUUID } from "node:crypto";

/** The commands for a new part that is a cylinder, standing on the ground. Lengths are in millimetres. */
export function cylinder(part: string, name: string, radius: number, height: number): object[] {
  const [sketch, center] = [randomUUID(), randomUUID()];
  const entities = [
    { id: center, construction: false, geometry: { type: "point", at: [0, 0] } },
    { id: randomUUID(), construction: false, geometry: { type: "circle", center, radius } },
  ];
  const outline = { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities, constraints: [] } };
  const body = { type: "extrude", sketch, distance: height, direction: "normal", operation: { type: "new_body" } };
  return [
    { type: "add_part", id: part, name },
    { type: "add_feature", part, feature: { id: sketch, name: "", kind: outline }, after: null },
    { type: "add_feature", part, feature: { id: randomUUID(), name: "", kind: body }, after: null },
  ];
}
