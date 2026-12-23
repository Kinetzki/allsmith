import { type Camera, type PlaneFrame, planePoint, projectToScreen, screenToPlane } from "../../../shared/geometry/camera";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";

/** Converts between the sketch plane and the screen. */
export interface SketchView {
  toScreen(at: Vec2): Vec2 | undefined;
  toPlane(screen: Vec2): Vec2 | undefined;
  /** Millimetres per pixel in the middle of the window. */
  perPixel: number;
}

export function sketchView(camera: Camera, plane: PlaneFrame): SketchView {
  const toPlane = (screen: Vec2) => screenToPlane(camera, plane, screen);
  const [a, b] = [toPlane([camera.width / 2, camera.height / 2]), toPlane([camera.width / 2 + 1, camera.height / 2])];
  return {
    toScreen: (at) => projectToScreen(camera, planePoint(plane, at)),
    toPlane,
    perPixel: a && b ? distance2(a, b) : 1,
  };
}
