import type { ShapeKind } from "../../../shared/contract";

export type StandardView = "front" | "back" | "left" | "right" | "top" | "bottom" | "isometric";
export type Projection = "orthographic" | "perspective";

/** `index` is the position among the faces or edges of the body's topology. */
export interface Pick {
  body: string;
  kind: ShapeKind;
  index: number;
}

/** The WebAssembly renderer as this feature sees it. Positions are CSS pixels from the top left. */
export interface Renderer {
  readonly backend: "webgpu" | "webgl2";
  setScene(bytes: Uint8Array): void;
  updateBodies(bytes: Uint8Array): void;
  removeBody(id: string): void;
  resize(cssWidth: number, cssHeight: number, pixelRatio: number): void;
  orbit(dx: number, dy: number): void;
  pan(dx: number, dy: number): void;
  zoom(factor: number, x: number, y: number): void;
  setStandardView(name: StandardView): void;
  setProjection(projection: Projection): void;
  fit(): void;
  lookAtPlane(origin: Float32Array, normal: Float32Array, up: Float32Array): void;
  pick(x: number, y: number): Pick | undefined;
  setHighlight(hover: Pick | undefined, selected: Pick[]): void;
  viewProjection(): Float32Array;
  render(): void;
  free(): void;
}

/**
 * The renderer calls `redraw` when a frame is due that nobody asked for. `render` then shows the picture
 * on a graphics device that replaced a lost one, or throws why it no longer can.
 */
export type CreateRenderer = (canvas: HTMLCanvasElement, redraw: () => void) => Promise<Renderer>;

export interface RendererModule {
  default(): Promise<unknown>;
  Viewport: { create: CreateRenderer };
}
