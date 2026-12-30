import type { ShownModel } from "../../shared/contract";
import { type Camera, type Focus, projectToScreen } from "../../shared/geometry/camera";
import { FrameDrawer } from "../../shared/renderer/FrameDrawer";
import type { Highlight, Pick, Projection, Renderer, StandardView } from "../../shared/renderer/types";
import { SceneSync, type SyncResult } from "./scene/SceneSync";

/** How much of the window something fills when the camera frames it. */
const FILL = 0.6;

/** From where a model is seen. */
export interface Standpoint {
  camera: Float64Array;
  projection: Projection;
}

export interface StandpointMemory {
  last: Standpoint | undefined;
  keep(standpoint: Standpoint): void;
}

/**
 * Owns one renderer: draws only after something changed and tells overlays about the camera.
 * Once disposed it ignores every call, because a freed renderer must not be touched again.
 */
export class ViewportController {
  private readonly scene: SceneSync;
  private readonly cameraListeners = new Set<() => void>();
  private readonly drawer: FrameDrawer;
  private size = { width: 1, height: 1 };
  private camera: Camera;
  private projection: Projection = "orthographic";
  private memory: StandpointMemory | undefined;
  /** From where the first picture is to be seen, instead of framing the model. */
  private start: Standpoint | undefined;
  private isEmpty = true;
  /** How far apart the parts of the model are to be shown. Nothing while it is to be put together. */
  private exploded: number | undefined;
  /** Whether they are, which takes an answer of the app first. */
  private isApart = false;
  /** Whether the app has last refused to say what is to be shown. */
  private hasFailed = false;
  private hidden: readonly string[] = [];
  private section: Float32Array | undefined;
  private extent: Float64Array | undefined;
  private renderer: Renderer | undefined;
  /** Revisions of the bodies on screen, of the last change to their model and of the last change to anything. */
  private revisions = { picture: -1, model: 0, project: 0 };

  /** `onLost` is told why when the picture can no longer be drawn, which is not tried again. */
  constructor(renderer: Renderer, onLost: (reason: unknown) => void) {
    this.renderer = renderer;
    this.drawer = new FrameDrawer(() => this.renderer?.render(), onLost);
    this.scene = new SceneSync({
      setScene: (bytes) => this.renderer?.setScene(bytes),
      updateBodies: (bytes) => this.renderer?.updateBodies(bytes),
      removeBody: (id) => this.renderer?.removeBody(id),
      setWays: (beginnings, ways) => this.renderer?.setWays(beginnings, ways),
    });
    this.camera = { ...this.size, viewProjection: renderer.viewProjection() };
  }

  readonly getCamera = (): Camera => this.camera;

  /** Whoever listens to the camera hears of it. */
  readonly getProjection = (): Projection => this.projection;

  /** Whether the parts are on their ways. Whoever listens to the camera hears of it. */
  readonly getIsApart = (): boolean => this.isApart;

  /** How far the model reaches, as the renderer says it. Whoever listens to the camera hears of a new one. */
  readonly getExtent = (): Float64Array | undefined => this.extent;

  readonly onCamera = (listener: () => void): (() => void) => {
    this.cameraListeners.add(listener);
    return () => this.cameraListeners.delete(listener);
  };

  /** The first picture is seen from where the last one was left, which is told again as soon as this one is. */
  resume(memory: StandpointMemory): void {
    this.memory = memory;
    this.start = memory.last;
  }

  async show(model: ShownModel): Promise<SyncResult> {
    const hasWays = this.exploded !== undefined;
    const result = await this.scene.sync(model, hasWays).catch((cause: unknown) => {
      this.hasFailed = true;
      throw cause;
    });
    this.hasFailed = false;
    this.revisions.picture = result.revision;
    // A board has no body until it has an edge. A part is drawn step by step, so its picture must not jump.
    const appears = model.type === "board" && this.isEmpty && result.bodyCount > 0;
    this.isEmpty = result.bodyCount === 0;
    const exploded = hasWays ? this.exploded : undefined;
    if (result.isNewModel || appears || this.isApart !== (exploded !== undefined)) this.frame(exploded);
    this.sceneChanged();
    return result;
  }

  /**
   * How far apart the parts are to be shown from now on, from 0 to 1, or nothing to put them together. Says whether
   * `show` has to be called for that: only the app knows where the parts go, and a question that is on its way already
   * does not ask for it. Putting them together takes back a question that has failed.
   */
  explode(exploded: number | undefined): boolean {
    const isSwitched = (this.exploded === undefined) !== (exploded === undefined);
    this.exploded = exploded;
    if (!this.isApart) return isSwitched && (exploded !== undefined || this.hasFailed);
    if (exploded === undefined) this.frame(undefined);
    else this.renderer?.explode(exploded);
    this.sceneChanged();
    return isSwitched && this.hasFailed;
  }

  /** Hides the bodies whose names start like these, also those that come later, and shows all others. */
  hide(starts: readonly string[]): void {
    if (String(starts) === String(this.hidden)) return;
    this.hidden = starts;
    this.renderer?.setHidden([...starts]);
    this.sceneChanged();
  }

  /** Cuts the model open at a plane as the renderer takes it, or closes it again. */
  cut(section: Float32Array | undefined): void {
    if (section === this.section) return;
    this.section = section;
    this.renderer?.setSection(section);
    this.cameraChanged();
  }

  /** The ids of all bodies in the picture that start like this. */
  bodiesOf(start: string): string[] {
    return this.scene.bodiesOf(start);
  }

  /** To be called first with the state that a model is opened at, and then for every change in order. */
  noteChange(revision: number, touchesModel: boolean): void {
    this.revisions.project = revision;
    if (touchesModel) this.revisions.model = revision;
  }

  /**
   * Whether positions in a topology of this revision are positions in the picture, too. Both are read on
   * their own, so either can already show a change that was not noted yet. A topology is dropped as soon
   * as its part changes, so it is never older than the model.
   */
  matches(topologyRevision: number | undefined): boolean {
    const { picture, model, project } = this.revisions;
    return topologyRevision !== undefined && picture >= model && Math.max(picture, topologyRevision) <= project;
  }

  resize(width: number, height: number, pixelRatio: number): void {
    if (width < 1 || height < 1) return;
    this.size = { width, height };
    this.renderer?.resize(width, height, pixelRatio);
    this.cameraChanged();
  }

  orbit(dx: number, dy: number): void {
    this.renderer?.orbit(dx, dy);
    this.cameraChanged();
  }

  pan(dx: number, dy: number): void {
    this.renderer?.pan(dx, dy);
    this.cameraChanged();
  }

  zoom(factor: number, x = this.size.width / 2, y = this.size.height / 2): void {
    this.renderer?.zoom(factor, x, y);
    this.cameraChanged();
  }

  fit(): void {
    this.renderer?.fit();
    this.cameraChanged();
  }

  setStandardView(view: StandardView): void {
    this.renderer?.setStandardView(view);
    this.cameraChanged();
  }

  setProjection(projection: Projection): void {
    this.renderer?.setProjection(projection);
    this.projection = projection;
    this.cameraChanged();
  }

  /** Faces a plane and brings what lies on it into the window, or the model when nothing does. */
  lookAt({ plane: { origin, normal, y }, around }: Focus): void {
    this.renderer?.lookAtPlane(new Float32Array(origin), new Float32Array(normal), new Float32Array(y));
    this.cameraChanged();
    if (around.length > 1) this.bringIntoView(around);
    else if (!this.isEmpty) this.fit();
  }

  pick(x: number, y: number): Pick | undefined {
    return this.renderer?.pick(x, y);
  }

  highlight(hover: Highlight | undefined, selected: Highlight[]): void {
    this.renderer?.setHighlight(hover, selected);
    this.invalidate();
  }

  invalidate(): void {
    this.drawer.invalidate();
  }

  dispose(): void {
    this.drawer.stop();
    this.cameraListeners.clear();
    if (this.renderer && !this.isEmpty) this.memory?.keep({ camera: this.renderer.camera(), projection: this.projection });
    this.renderer?.free();
    this.renderer = undefined;
  }

  /** Shows the whole model. An exploded one is framed as large as it is when it is fully apart. */
  private frame(exploded: number | undefined): void {
    this.isApart = exploded !== undefined;
    this.renderer?.explode(this.isApart ? 1 : 0);
    const { start } = this;
    this.start = undefined;
    if (start) {
      this.renderer?.setCamera(start.camera);
      this.projection = start.projection;
    } else this.renderer?.fit();
    if (exploded !== undefined) this.renderer?.explode(exploded);
  }

  private bringIntoView(points: Focus["around"]): void {
    const seen = points.flatMap((point) => {
      const at = projectToScreen(this.camera, point);
      return at ? [at] : [];
    });
    const [xs, ys] = [seen.map(([x]) => x), seen.map(([, y]) => y)];
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const { width, height } = this.size;
    const factor = FILL * Math.min(width / (right - left), height / (bottom - top));
    if (!Number.isFinite(factor) || factor <= 0) return;
    this.pan(width / 2 - (left + right) / 2, height / 2 - (top + bottom) / 2);
    this.zoom(factor);
  }

  /** To be called instead of `cameraChanged` when the model may reach further than before, or less far. */
  private sceneChanged(): void {
    const extent = this.renderer?.extent();
    if (String(extent) !== String(this.extent)) this.extent = extent;
    this.cameraChanged();
  }

  private cameraChanged(): void {
    if (!this.renderer) return;
    this.camera = { ...this.size, viewProjection: this.renderer.viewProjection() };
    for (const listener of [...this.cameraListeners]) listener();
    this.invalidate();
  }
}
