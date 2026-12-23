import type { SketchPlane } from "../contract";
import type { PlaneFrame } from "./camera";
import { cross } from "./vector";

export const DATUM_PLANES = [
  { value: "xy", label: "Top (XY)" },
  { value: "xz", label: "Front (XZ)" },
  { value: "yz", label: "Right (YZ)" },
] as const;

export const frameOf = ({ origin, x_direction, normal }: SketchPlane): PlaneFrame => ({
  origin,
  x: x_direction,
  y: cross(normal, x_direction),
  normal,
});
