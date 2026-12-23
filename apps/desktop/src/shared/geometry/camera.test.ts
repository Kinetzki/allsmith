import { describe, expect, it } from "vitest";

import { type Camera, type PlaneFrame, planePoint, projectToScreen, screenToPlane } from "./camera";
import type { Vec2 } from "./vector";

const [WIDTH, HEIGHT] = [1600, 1000];
const XY: PlaneFrame = { origin: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], normal: [0, 0, 1] };
const XZ: PlaneFrame = { origin: [0, 0, 0], x: [1, 0, 0], y: [0, 0, 1], normal: [0, -1, 0] };

/** Looks along -Z after turning by `tilt` around X. The window shows this many millimetres from left to right. */
function orthographic(field: number, tilt = 0): Camera {
  const [across, up] = [2 / field, (2 / field) * (WIDTH / HEIGHT)];
  const [cos, sin] = [Math.cos(tilt), Math.sin(tilt)];
  const depth = 1e-3 / field;
  const viewProjection = new Float32Array([across, 0, 0, 0, 0, up * cos, depth * sin, 0, 0, -up * sin, depth * cos, 0, 0, 0, 0.5, 1]);
  return { width: WIDTH, height: HEIGHT, viewProjection };
}

/** Looks along -Z from this height, half as wide as high. */
function perspective(height: number): Camera {
  const viewProjection = new Float32Array([1, 0, 0, 0, 0, 1.6, 0, 0, 0, 0, 0, -1, 0, 0, 0.1, height]);
  return { width: WIDTH, height: HEIGHT, viewProjection };
}

describe("screenToPlane", () => {
  it.each([
    ["a millimetre", orthographic(1)],
    ["a part", orthographic(200)],
    ["a sketch 2.7 km wide", orthographic(2.7e6)],
    ["a tilted plane", orthographic(200, 1.5)],
    ["a large tilted plane", orthographic(2.7e6, 1.5)],
    ["a perspective view", perspective(300)],
    ["a perspective view from far away", perspective(3e6)],
  ])("finds the point under the pointer in %s", (_, camera) => {
    const pointer: Vec2 = [1200, 300];
    const found = screenToPlane(camera, XY, pointer);
    const back = found && projectToScreen(camera, planePoint(XY, found));
    expect(back?.[0]).toBeCloseTo(pointer[0], 1);
    expect(back?.[1]).toBeCloseTo(pointer[1], 1);
  });

  it.each([
    ["from above", orthographic(200), XZ],
    ["from the front", orthographic(200, -Math.PI / 2), XY],
    ["from the front, very large", orthographic(2.7e6, -Math.PI / 2), XY],
    ["from the front, very small", orthographic(0.01, -Math.PI / 2), XY],
  ])("finds nothing on a plane that is seen edge-on %s", (_, camera, plane) => {
    expect(screenToPlane(camera, plane, [1200, 300])).toBeUndefined();
  });
});
