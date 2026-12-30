import type { AxisRef, BasePlane, PlaneRef, ShapeRef, SketchPlane, Topology } from "../shared/contract";
import { add, cross, dot, scale, subtract, type Vec3 } from "../shared/geometry/vector";

const [ORIGIN, X, Y, Z]: Vec3[] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]];
const AXES = { x: X, y: Y, z: Z } as Record<"x" | "y" | "z", Vec3>;
const DATUM = {
  xy: { origin: ORIGIN, x_direction: X, normal: Z },
  xz: { origin: ORIGIN, x_direction: X, normal: [0, -1, 0] },
  yz: { origin: ORIGIN, x_direction: Y, normal: X },
} as Record<"xy" | "xz" | "yz", SketchPlane>;

/** Undefined when a face or edge does not exist. The stand-in knows no line of a sketch as an axis. */
export function sketchPlane(plane: PlaneRef, { bodies }: Topology): SketchPlane | undefined {
  const onFace = ({ name }: ShapeRef): SketchPlane | undefined => {
    const face = bodies.flatMap(({ faces }) => faces).find(({ reference }) => reference.name === name);
    return face && { origin: face.origin, x_direction: face.x_direction, normal: face.direction };
  };
  const base = (from: BasePlane) => (from.type === "face" ? onFace(from.face) : DATUM[from.type]);
  const axis = (around: AxisRef): { origin: Vec3; direction: Vec3 } | undefined => {
    if (around.type === "sketch_line") return undefined;
    if (around.type !== "edge") return { origin: [0, 0, 0], direction: AXES[around.type] };
    return bodies.flatMap(({ edges }) => edges).find(({ reference }) => reference.name === around.edge.name);
  };
  const lying = () => {
    switch (plane.type) {
      case "middle": {
        const [first, second] = [onFace(plane.first), onFace(plane.second)];
        return first && second && moved(first, wayTo(first, second.origin) / 2);
      }
      case "turned": {
        const [from, around] = [base(plane.from), axis(plane.around)];
        if (!from || !around) return undefined;
        const isAlong = Math.abs(dot(from.normal, around.direction)) < 1e-6;
        const { origin, x_direction, normal } = isAlong ? moved(from, wayTo(from, around.origin)) : from;
        const turn = (vector: Vec3) => turned(vector, around.direction, plane.angle);
        const placed = add(around.origin, turn(subtract(origin, around.origin)));
        return { origin: placed, x_direction: turn(x_direction), normal: turn(normal) };
      }
      default:
        return base(plane);
    }
  };
  const found = lying();
  return found && moved(found, plane.offset ?? 0);
}

const moved = (plane: SketchPlane, by: number): SketchPlane => ({ ...plane, origin: add(plane.origin, scale(plane.normal, by)) });

/** How far the plane has to move along its normal to go through the point. */
const wayTo = ({ origin, normal }: SketchPlane, point: Vec3) => dot(subtract(point, origin), normal);

/** Counter-clockwise when the axis points at you. */
function turned(vector: Vec3, axis: Vec3, degrees: number): Vec3 {
  const angle = (degrees * Math.PI) / 180;
  const across = add(scale(vector, Math.cos(angle)), scale(cross(axis, vector), Math.sin(angle)));
  return add(across, scale(axis, dot(axis, vector) * (1 - Math.cos(angle))));
}
