import { add, dot, scale, subtract, type Vec2, type Vec3 } from "./vector";

/** What overlays need to draw on top of the model. */
export interface Camera {
  /** CSS pixels. */
  width: number;
  height: number;
  /** Column-major, model millimetres to clip space. */
  viewProjection: ArrayLike<number>;
}

export interface PlaneFrame {
  origin: Vec3;
  x: Vec3;
  y: Vec3;
  normal: Vec3;
}

/** A plane to look at, and points that should be in the window. */
export interface Focus {
  plane: PlaneFrame;
  around: Vec3[];
}

type Vec4 = [number, number, number, number];

const at = (m: ArrayLike<number>, index: number) => m[index] ?? 0;

function transform(m: ArrayLike<number>, [x, y, z, w]: Vec4): Vec4 {
  const row = (r: number) => at(m, r) * x + at(m, r + 4) * y + at(m, r + 8) * z + at(m, r + 12) * w;
  return [row(0), row(1), row(2), row(3)];
}

/** Undefined for points behind a perspective camera. */
export function projectToScreen(camera: Camera, point: Vec3): Vec2 | undefined {
  const [x, y, , w] = transform(camera.viewProjection, [...point, 1]);
  if (w <= 1e-9) return undefined;
  return [((x / w + 1) / 2) * camera.width, ((1 - y / w) / 2) * camera.height];
}

export const planePoint = (frame: PlaneFrame, [x, y]: Vec2): Vec3 =>
  add(frame.origin, add(scale(frame.x, x), scale(frame.y, y)));

export const toPlane = (frame: PlaneFrame, point: Vec3): Vec2 => {
  const offset = subtract(point, frame.origin);
  return [dot(offset, frame.x), dot(offset, frame.y)];
};

/** The slope between a view ray and a plane that is only rounding in the camera's single precision. */
const EDGE_ON = 1e-6;

/** Where the view ray through a screen point meets the plane. Undefined when seen edge-on. */
export function screenToPlane(camera: Camera, frame: PlaneFrame, [sx, sy]: Vec2): Vec2 | undefined {
  // The plane point (u, v) lands on the screen where clip = A + uB + vC, so two linear equations give u and v.
  const a = transform(camera.viewProjection, [...frame.origin, 1]);
  const b = transform(camera.viewProjection, [...frame.x, 0]);
  const c = transform(camera.viewProjection, [...frame.y, 0]);
  const nx = (sx / camera.width) * 2 - 1;
  const ny = 1 - (sy / camera.height) * 2;
  const [b1, c1, d1] = [b[0] - nx * b[3], c[0] - nx * c[3], nx * a[3] - a[0]];
  const [b2, c2, d2] = [b[1] - ny * b[3], c[1] - ny * c[3], ny * a[3] - a[1]];
  const determinant = b1 * c2 - b2 * c1;
  // The view ray along x, y and the normal. Judging its slant and not its length works at every scale.
  const n = transform(camera.viewProjection, [...frame.normal, 0]);
  const [n1, n2] = [n[0] - nx * n[3], n[1] - ny * n[3]];
  const ray = Math.hypot(c1 * n2 - c2 * n1, n1 * b2 - n2 * b1, determinant);
  if (Math.abs(determinant) <= ray * EDGE_ON) return undefined;
  return [(d1 * c2 - d2 * c1) / determinant, (b1 * d2 - b2 * d1) / determinant];
}
