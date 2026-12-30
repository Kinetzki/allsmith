import type { SceneRequest } from "../contract";
import type { Vec2 } from "../geometry/vector";
import { FrameDrawer } from "../renderer/FrameDrawer";
import type { FlatRenderer } from "../renderer/types";
import type { Place } from "../state/itemSelection";
import { Overlay } from "./Overlay";
import { SceneFeed } from "./SceneFeed";

/** So many pixels apart, two places tell well enough how large a pixel is. */
const SPAN = 1000;
/** So many millimetres around a place can be seen at every scale that makes sense. */
const AROUND = 100;

/** The part of a page or board that is seen. */
export interface Sight {
  /** The place in the middle. */
  at: Vec2;
  /** How many millimetres a pixel shows. */
  perPixel: number;
}

/** Nothing stands for all of the page or board. */
export interface SightMemory {
  last: Sight | undefined;
  keep(sight: Sight | undefined): void;
}

/**
 * Owns one renderer for pages and boards, and draws only after something changed. Once disposed it ignores
 * every call, because a freed renderer must not be touched again.
 */
export class FlatController {
  /** What the open tool shows over the picture. */
  readonly overlay: Overlay;
  private readonly drawer: FrameDrawer;
  private readonly feed: SceneFeed;
  private readonly cameraListeners = new Set<() => void>();
  private readonly overlayListeners = new Set<() => void>();
  private renderer: FlatRenderer | undefined;
  private size = { width: 1, height: 1 };
  private hasPicture = false;
  /** Until the first picture is there, a frame would only be a white flash. */
  private isBlank = true;
  /** Nobody has moved the camera, so everything stays in view when the pane gets another size. */
  private isWhole = true;
  private memory: SightMemory | undefined;
  /** What to do with the first picture: show again what was seen before, and go to a place that was sought since. */
  private first: { sight?: Sight | undefined; place?: Place } = {};

  /** `onLost` is told why when the picture can no longer be drawn, which is not tried again. */
  constructor(renderer: FlatRenderer, onLost: (reason: unknown) => void) {
    this.renderer = renderer;
    this.drawer = new FrameDrawer(() => this.renderer?.render(), onLost);
    this.overlay = new Overlay(
      () => (this.hasPicture ? this.renderer : undefined),
      () => {
        tell(this.overlayListeners);
        this.changed();
      },
    );
    this.feed = new SceneFeed({
      marks: () => this.renderer?.marks() ?? {},
      update: (bytes, revision) => {
        this.update(bytes);
        this.overlay.follow(revision);
      },
      clear: () => this.clear(),
    });
  }

  readonly onCamera = (listener: () => void): (() => void) => listen(this.cameraListeners, listener);
  readonly onOverlay = (listener: () => void): (() => void) => listen(this.overlayListeners, listener);

  /** Opens a page or board, or renews its picture. Resolves to `false` when something else is open by then. */
  async show(request: SceneRequest): Promise<boolean> {
    try {
      return await this.feed.show(request);
    } catch (cause) {
      this.overlay.giveUp();
      throw cause;
    }
  }

  /**
   * Shows an encoded picture that belongs to no page or board, in place of the last one. With `isRenewal` the camera
   * stays where it is.
   */
  showPicture(bytes: Uint8Array, isRenewal = false): void {
    if (!isRenewal) this.clear();
    try {
      this.update(bytes);
    } catch (cause) {
      if (isRenewal) this.clear();
      throw cause;
    }
  }

  /** The first picture begins where the last one was left, which is told again as soon as this one is. */
  resume(memory: SightMemory): void {
    this.memory = memory;
    this.first.sight = memory.last;
  }

  /** Brings a place into view, as soon as there is a picture. */
  lookAt(place: Place | "everything"): void {
    if (place === "everything") return this.fit();
    if (!this.hasPicture) this.first.place = place;
    this.renderer?.show(...place.at, place.radius, place.isClose ?? false);
    this.isWhole = false;
    this.cameraChanged();
  }

  /** Shows the points of a grid with this distance in millimetres. */
  setGrid(step: number | undefined): void {
    this.renderer?.setGrid(step);
    this.changed();
  }

  resize(width: number, height: number, pixelRatio: number): void {
    if (width < 1 || height < 1) return;
    this.size = { width, height };
    this.renderer?.resize(width, height, pixelRatio);
    if (this.isWhole && this.hasPicture) this.renderer?.fit();
    this.cameraChanged();
  }

  pan(dx: number, dy: number): void {
    this.renderer?.pan(dx, dy);
    this.isWhole = false;
    this.cameraChanged();
  }

  zoom(factor: number, x = this.size.width / 2, y = this.size.height / 2): void {
    this.renderer?.zoom(factor, x, y);
    this.isWhole = false;
    this.cameraChanged();
  }

  fit(): void {
    this.first = {};
    this.renderer?.fit();
    this.isWhole = true;
    this.cameraChanged();
  }

  /** The uppermost item below a pixel, among those that are meant. */
  pick(x: number, y: number, isMeant: (item: string) => boolean = () => true): string | undefined {
    return this.renderer?.pick(x, y).find(isMeant);
  }

  /** Where a pixel lies on the page or board, in millimetres. Nothing while there is no picture. */
  position(x: number, y: number): Vec2 | undefined {
    const at = this.hasPicture ? this.renderer?.position(x, y) : undefined;
    return at && [at[0] ?? 0, at[1] ?? 0];
  }

  /** How many millimetres a pixel shows. */
  perPixel(): number {
    const [from, to] = [this.position(0, 0), this.position(SPAN, 0)];
    return from && to ? Math.abs(to[0] - from[0]) / SPAN : 1;
  }

  /** The pixel that shows a place. Nothing while there is no picture. */
  pixelOf([x, y]: Vec2): Vec2 | undefined {
    const [from, to] = [this.position(0, 0), this.position(SPAN, SPAN)];
    return from && to && [((x - from[0]) / (to[0] - from[0])) * SPAN, ((y - from[1]) / (to[1] - from[1])) * SPAN];
  }

  highlight(hover: string | undefined, selected: string[]): void {
    this.renderer?.setHighlight(hover, selected);
    this.changed();
  }

  /** Dims everything but these items, as long as there are any. */
  light(items: string[]): void {
    this.renderer?.setLit(items);
    this.changed();
  }

  /** The renderer asks for this itself when it has something to say, such as that its graphics device is lost. */
  invalidate(): void {
    this.drawer.invalidate();
  }

  dispose(): void {
    this.drawer.stop();
    this.cameraListeners.clear();
    this.overlayListeners.clear();
    this.memory?.keep(this.sight());
    this.renderer?.free();
    this.renderer = undefined;
  }

  private update(bytes: Uint8Array): void {
    this.renderer?.update(bytes);
    const isFirst = !this.hasPicture;
    this.hasPicture = true;
    this.isBlank = false;
    if (isFirst) this.begin();
    this.cameraChanged();
  }

  private begin(): void {
    const { sight, place } = this.first;
    this.first = {};
    if (!sight) return;
    // The renderer is told how much is to be seen, not at which scale. So it is asked once to learn that.
    this.renderer?.show(...sight.at, AROUND, true);
    this.renderer?.show(...sight.at, (AROUND * sight.perPixel) / this.perPixel(), true);
    this.isWhole = false;
    if (place) this.renderer?.show(...place.at, place.radius, place.isClose ?? false);
  }

  /** What is seen, unless that is everything. */
  private sight(): Sight | undefined {
    if (!this.hasPicture) return this.first.sight;
    const { width, height } = this.size;
    const at = this.isWhole ? undefined : this.position(width / 2, height / 2);
    return at && { at, perPixel: this.perPixel() };
  }

  private clear(): void {
    this.renderer?.clear();
    this.hasPicture = false;
    this.isWhole = true;
    this.overlay.forget();
    this.cameraChanged();
  }

  private cameraChanged(): void {
    tell(this.cameraListeners);
    this.changed();
  }

  private changed(): void {
    if (!this.isBlank) this.invalidate();
  }
}

type Listeners = Set<() => void>;

const tell = (listeners: Listeners): void => {
  for (const listener of [...listeners]) listener();
};

function listen(listeners: Listeners, listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
