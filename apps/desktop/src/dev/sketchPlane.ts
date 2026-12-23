import type { PlaneRef, SketchPlane, Topology } from "../shared/contract";
import { scale, type Vec3 } from "../shared/geometry/vector";

const [X, Y, Z]: Vec3[] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

const DATUM = {
  xy: { x_direction: X, normal: Z },
  xz: { x_direction: X, normal: [0, -1, 0] },
  yz: { x_direction: Y, normal: X },
} as Record<"xy" | "xz" | "yz", Omit<SketchPlane, "origin">>;

/** Undefined when the face does not exist. */
export function sketchPlane(plane: PlaneRef, topology: Topology): SketchPlane | undefined {
  if (plane.type !== "face") {
    const datum = DATUM[plane.type];
    return { ...datum, origin: scale(datum.normal, plane.offset) };
  }
  const face = topology.bodies.flatMap(({ faces }) => faces).find(({ reference }) => reference.name === plane.face.name);
  return face && { origin: face.origin, x_direction: face.x_direction, normal: face.direction };
}
