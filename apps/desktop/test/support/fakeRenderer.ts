import type { Pick, Renderer } from "../../src/features/viewport";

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

/** Writes down what it is told, and refuses to be used after it was freed, like the real one. */
export class FakeRenderer implements Renderer {
  readonly calls: { name: string; args: unknown[] }[] = [];
  /** What lies under the pointer. */
  under: Pick | undefined;
  failure: Error | undefined;
  isFree = false;

  constructor(readonly backend: "webgpu" | "webgl2" = "webgpu") {}

  setScene = this.record("setScene");
  updateBodies = this.record("updateBodies");
  removeBody = this.record("removeBody");
  resize = this.record("resize");
  orbit = this.record("orbit");
  pan = this.record("pan");
  zoom = this.record("zoom");
  setStandardView = this.record("setStandardView");
  setProjection = this.record("setProjection");
  fit = this.record("fit");
  lookAtPlane = this.record("lookAtPlane");
  setHighlight = this.record("setHighlight");

  pick(): Pick | undefined {
    this.check();
    return this.under;
  }

  viewProjection(): Float32Array {
    this.check();
    return topDown();
  }

  render(): void {
    this.check();
    this.calls.push({ name: "render", args: [] });
    if (this.failure) throw this.failure;
  }

  free(): void {
    this.check();
    this.isFree = true;
  }

  names(): string[] {
    return this.calls.map(({ name }) => name);
  }

  count(name: string): number {
    return this.names().filter((other) => other === name).length;
  }

  last(name: string): unknown[] | undefined {
    return this.calls.filter((call) => call.name === name).at(-1)?.args;
  }

  private record(name: string) {
    return (...args: unknown[]): void => {
      this.check();
      this.calls.push({ name, args });
    };
  }

  private check(): void {
    if (this.isFree) throw new Error("null pointer passed to rust");
  }
}
