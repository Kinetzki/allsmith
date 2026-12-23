import type { ModelRef } from "../../shared/contract";
import { type Camera, type Focus, projectToScreen } from "../../shared/geometry/camera";
import type { Pick, Projection, Renderer, StandardView } from "./renderer/types";
import { SceneSync, type SyncResult } from "./scene/SceneSync";

/** How much of the window something fills when the camera frames it. */
const FILL = 0.6;

/**
 * Owns one renderer: draws only after something changed and tells overlays about the camera.
 * Once disposed it ignores every call, because a freed renderer must not be touched again.
 */
export class ViewportController {
  private readonly scene: SceneSync;
  private readonly cameraListeners = new Set<() => void>();
  private frame: number | undefined;
  private size = { width: 1, height: 1 };
  private camera: Camera;
  private isEmpty = true;
  private renderer: Renderer | undefined;
  private isBroken = false;
  /** Revisions of the bodies on screen, of the last change to their model and of the last change to anything. */
  private revisions = { picture: -1, model: 0, project: 0 };

  /** `onLost` is told why when the picture can no longer be drawn, which is not tried again. */
  constructor(
    renderer: Renderer,
    private readonly onLost: (reason: unknown) => void,
  ) {
    this.renderer = renderer;
    this.scene = new SceneSync({
      setScene: (bytes) => this.renderer?.setScene(bytes),
      updateBodies: (bytes) => this.renderer?.updateBodies(bytes),
      removeBody: (id) => this.renderer?.removeBody(id),
    });
    this.camera = { ...this.size, viewProjection: renderer.viewProjection() };
  }

  readonly getCamera = (): Camera => this.camera;

  readonly onCamera = (listener: () => void): (() => void) => {
    this.cameraListeners.add(listener);
    return () => this.cameraListeners.delete(listener);
  };

  async show(model: ModelRef): Promise<SyncResult> {
    const result = await this.scene.sync(model);
    this.revisions.picture = result.revision;
    this.isEmpty = result.bodyCount === 0;
    if (result.isNewModel) this.renderer?.fit();
    this.cameraChanged();
    return result;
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

  highlight(hover: Pick | undefined, selected: Pick[]): void {
    this.renderer?.setHighlight(hover, selected);
    this.invalidate();
  }

  /** Draws with the next frame. */
  invalidate(): void {
    if (!this.renderer || this.isBroken) return;
    this.frame ??= requestAnimationFrame(() => {
      this.frame = undefined;
      try {
        this.renderer?.render();
      } catch (cause) {
        this.isBroken = true;
        this.onLost(cause);
      }
    });
  }

  dispose(): void {
    if (this.frame !== undefined) cancelAnimationFrame(this.frame);
    this.cameraListeners.clear();
    this.renderer?.free();
    this.renderer = undefined;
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

  private cameraChanged(): void {
    if (!this.renderer) return;
    this.camera = { ...this.size, viewProjection: this.renderer.viewProjection() };
    for (const listener of [...this.cameraListeners]) listener();
    this.invalidate();
  }
}
