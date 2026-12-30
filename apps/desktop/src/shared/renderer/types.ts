import type { ShapeKind } from "../contract";

export type StandardView = "front" | "back" | "left" | "right" | "top" | "bottom" | "isometric";
export type Projection = "orthographic" | "perspective";

/** `index` is the position among the faces or edges of the body's topology. */
export interface Pick {
  body: string;
  kind: ShapeKind;
  index: number;
}

/** What can be lit up: a face, an edge, or all faces of a body. */
export type Highlight = Pick | { body: string; kind: "body"; index: 0 };

/** What both kinds of view can do. Positions are CSS pixels from the top left. */
interface CanvasRenderer {
  readonly backend: "webgpu" | "webgl2";
  resize(cssWidth: number, cssHeight: number, pixelRatio: number): void;
  pan(dx: number, dy: number): void;
  zoom(factor: number, x: number, y: number): void;
  fit(): void;
  render(): void;
  free(): void;
}

/** Shows solid bodies. */
export interface Renderer extends CanvasRenderer {
  setScene(bytes: Uint8Array): void;
  updateBodies(bytes: Uint8Array): void;
  removeBody(id: string): void;
  /**
   * Where bodies go until everything is fully apart: three millimetres for each beginning of their names. Holds for
   * bodies that come later, too.
   */
  setWays(beginnings: string[], ways: Float32Array): void;
  /** How much of their ways the bodies have gone, from 0 to 1. Leaves the camera alone. */
  explode(share: number): void;
  /** Hides the bodies whose names begin like these, also those that come later, and shows all others. */
  setHidden(beginnings: string[]): void;
  /**
   * Cuts the model open, or closes it again. The plane has three numbers for its normal and one for its distance from
   * the origin. What lies where the normal points to is not shown.
   */
  setSection(plane: Float32Array | undefined): void;
  /** The least and the greatest corner of all that is not hidden, whether it is cut away or not. */
  extent(): Float64Array | undefined;
  orbit(dx: number, dy: number): void;
  setStandardView(name: StandardView): void;
  setProjection(projection: Projection): void;
  /** Where the viewer stands. Only `setCamera` knows what the numbers mean. */
  camera(): Float64Array;
  /** Goes back to where a view stood when it was asked for its `camera`. */
  setCamera(camera: Float64Array): void;
  lookAtPlane(origin: Float32Array, normal: Float32Array, up: Float32Array): void;
  pick(x: number, y: number): Pick | undefined;
  setHighlight(hover: Highlight | undefined, selected: Highlight[]): void;
  viewProjection(): Float32Array;
}

/** Shows a page or a board, in millimetres with y pointing up. */
export interface FlatRenderer extends CanvasRenderer {
  /**
   * Shows the scene that an update leads to. Only the first one, and the first after `clear`, moves the
   * camera, to show all of it. Throws and changes nothing when the update does not follow on `marks`.
   */
  update(bytes: Uint8Array): void;
  /** Tells which content each piece of the picture has, by the piece's name. */
  marks(): Record<string, string>;
  /** Forgets the scene, what is lit in it, the highlight, the preview and the lines above it. */
  clear(): void;
  /** Brings a place into view, as soon as there is a scene. With `isClose` it also comes as near as `radius`. */
  show(x: number, y: number, radius: number, isClose: boolean): void;
  /** The names of the items there, uppermost first. */
  pick(x: number, y: number): string[];
  /** Where a pixel lies on the page or board. */
  position(x: number, y: number): Float64Array;
  /** Stays over updates, and waits for items that are not in the scene yet. */
  setHighlight(hover: string | undefined, selected: string[]): void;
  /** Dims everything but these items, until there are none. Stays over updates, like the highlight. */
  setLit(items: string[]): void;
  /** Shows an encoded scene above the picture, in place of the last preview. Throws when it is damaged. */
  setPreview(bytes: Uint8Array): void;
  /** Takes items out of the picture and shows them as the preview instead, also over updates. */
  lift(items: string[]): void;
  /** Shows items a second time, as the preview. The picture keeps them, too. */
  copy(items: string[]): void;
  /**
   * Where the preview lies, counted from where it lay at first: mirrored left to right at the vertical line
   * through (x, y), then turned counterclockwise around (x, y), then moved.
   */
  placePreview(dx: number, dy: number, degrees: number, mirrored: boolean, x: number, y: number): void;
  /** What was lifted is back in the picture with the same frame. */
  clearPreview(): void;
  /**
   * Lines above everything else, each as x and y of both ends and its width. `counts` says how many of them have
   * each of the colours, which are four bytes each. A width of 0 is as thin as the screen allows.
   */
  setGuides(colors: Uint8Array, counts: Uint32Array, strokes: Float32Array): void;
  /** Points with this distance, starting at (0, 0). Stays over `clear`. */
  setGrid(step: number | undefined): void;
}

/**
 * The renderer calls `redraw` when a frame is due that nobody asked for. `render` then shows the picture
 * on a graphics device that replaced a lost one, or throws why it no longer can.
 */
export type Create<R> = (canvas: HTMLCanvasElement, redraw: () => void) => Promise<R>;

export type CreateRenderer = Create<Renderer>;
export type CreateFlatRenderer = Create<FlatRenderer>;

export interface RendererModule {
  default(): Promise<unknown>;
  Viewport: { create: CreateRenderer };
  FlatViewport: { create: CreateFlatRenderer };
}
