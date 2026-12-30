import type { Pick, Renderer } from "../../src/shared/renderer/types";
import { CallRecorder } from "./callRecorder";

const WIDTH = 800;
const HEIGHT = 600;
const PIXELS_PER_MM = 5;

/** Looks straight down at the XY plane with the origin in the middle. One millimetre is 5 pixels. */
const topDown = (): Float32Array => {
  const matrix = new Float32Array(16);
  matrix[0] = (2 * PIXELS_PER_MM) / WIDTH;
  matrix[5] = (2 * PIXELS_PER_MM) / HEIGHT;
  matrix[10] = -0.001;
  matrix[14] = 0.5;
  matrix[15] = 1;
  return matrix;
};

export const camera = { width: WIDTH, height: HEIGHT, viewProjection: topDown() };

/** Pixel position of a point in the XY plane. */
export const onScreen = (x: number, y: number) => ({
  clientX: WIDTH / 2 + x * PIXELS_PER_MM,
  clientY: HEIGHT / 2 - y * PIXELS_PER_MM,
});

export class FakeRenderer extends CallRecorder implements Renderer {
  /** What lies under the pointer. */
  under: Pick | undefined;
  /** What it says when it is asked for its camera. */
  standpoint = new Float64Array([1, 2, 3]);
  /** What it says when it is asked how far the model reaches. */
  reach: Float64Array | undefined = new Float64Array([0, 0, 0, 60, 40, 20]);

  setScene = this.record("setScene");
  updateBodies = this.record("updateBodies");
  removeBody = this.record("removeBody");
  setWays = this.record("setWays");
  explode = this.record("explode");
  setHidden = this.record("setHidden");
  setSection = this.record("setSection");
  resize = this.record("resize");
  orbit = this.record("orbit");
  pan = this.record("pan");
  zoom = this.record("zoom");
  setStandardView = this.record("setStandardView");
  setProjection = this.record("setProjection");
  setCamera = this.record("setCamera");
  fit = this.record("fit");
  lookAtPlane = this.record("lookAtPlane");
  setHighlight = this.record("setHighlight");

  pick(): Pick | undefined {
    this.check();
    return this.under;
  }

  extent(): Float64Array | undefined {
    this.check();
    return this.reach;
  }

  camera(): Float64Array {
    this.check();
    return this.standpoint;
  }

  viewProjection(): Float32Array {
    this.check();
    return topDown();
  }
}
