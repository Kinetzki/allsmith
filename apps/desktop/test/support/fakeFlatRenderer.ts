import type { Vec2 } from "../../src/shared/geometry/vector";
import type { FlatRenderer } from "../../src/shared/renderer/types";
import { CallRecorder } from "./callRecorder";

const PIXELS_PER_MM = 5;
const HEIGHT = 600;

/** Where the stand-in shows a place of the page or board. */
export const pixelOf = ([x, y]: Vec2) => ({ clientX: x * PIXELS_PER_MM, clientY: HEIGHT - y * PIXELS_PER_MM });

/** The middle of what can be seen, and how far one sees from there, in millimetres. */
interface Sight {
  at: number[];
  reach: number;
}

const EVERYTHING: Sight = { at: [0, 0], reach: 100 };
const NEAREST = 0.5;
const FARTHEST = 2000;

/** An update for the stand-in renderer. It names the pieces of the picture that it leads to, with their marks. */
export const sceneOf = (marks: Record<string, string>): ArrayBuffer =>
  new TextEncoder().encode(JSON.stringify(marks)).buffer;

interface Sought extends Sight {
  isClose: boolean;
}

/** Goes farther away to see a place, and nearer only when it is wanted. */
const seeing = ({ reach }: Sight, { at, reach: least, isClose }: Sought): Sight => ({
  at,
  reach: isClose ? least : Math.max(reach, least),
});

/**
 * Moves its sight by the rules of the real one. Only for the pointer, its lower left corner is always the origin
 * of the page or board, and one millimetre is 5 pixels.
 */
export class FakeFlatRenderer extends CallRecorder implements FlatRenderer {
  /** The names of what lies under the pointer, uppermost first. */
  under: string[] = [];
  /** How many of the next updates do not follow on what is there. */
  misfits = 0;
  sight = EVERYTHING;
  /** The items that are taken out of the picture, or the marks of a picture of its own. */
  preview: string[] | Record<string, string> | undefined;
  /** The items that the preview shows a second time. */
  copied: string[] | undefined;
  private pieces: Record<string, string> | undefined;
  private sought: Sought | undefined;

  resize = this.record("resize");
  pan = this.record("pan");
  setHighlight = this.record("setHighlight");
  setLit = this.record("setLit");
  placePreview = this.record("placePreview");
  setGrid = this.record("setGrid");
  setGuides = this.record("setGuides");

  zoom(factor: number, x: number, y: number): void {
    this.record("zoom")(factor, x, y);
    const { at, reach } = this.sight;
    if (this.pieces) this.sight = { at, reach: Math.min(Math.max(reach / factor, NEAREST), FARTHEST) };
  }

  fit(): void {
    this.record("fit")();
    this.sought = undefined;
    this.sight = EVERYTHING;
  }

  show(x: number, y: number, radius: number, isClose: boolean): void {
    this.record("show")(x, y, radius, isClose);
    const place = { at: [x, y], reach: radius, isClose };
    if (this.pieces) this.sight = seeing(this.sight, place);
    else this.sought = place;
  }

  update(bytes: Uint8Array): void {
    this.record("update")(bytes);
    if (bytes.length === 0) throw new Error("the update has no content");
    if (this.misfits > 0) {
      this.misfits -= 1;
      throw new Error("a piece is missing");
    }
    if (!this.pieces) this.sight = this.sought ? seeing(EVERYTHING, this.sought) : EVERYTHING;
    this.sought = undefined;
    this.pieces = JSON.parse(new TextDecoder().decode(bytes)) as Record<string, string>;
  }

  marks(): Record<string, string> {
    this.check();
    return { ...this.pieces };
  }

  clear(): void {
    this.record("clear")();
    this.pieces = undefined;
    this.sought = undefined;
    this.preview = this.copied = undefined;
  }

  setPreview(bytes: Uint8Array): void {
    this.record("setPreview")(bytes);
    this.preview = JSON.parse(new TextDecoder().decode(bytes)) as Record<string, string>;
    this.copied = undefined;
  }

  lift(items: string[]): void {
    this.record("lift")(items);
    this.preview = items;
    this.copied = undefined;
  }

  copy(items: string[]): void {
    this.record("copy")(items);
    this.preview = undefined;
    this.copied = items;
  }

  clearPreview(): void {
    this.record("clearPreview")();
    this.preview = this.copied = undefined;
  }

  pick(): string[] {
    this.check();
    const { preview, under } = this;
    return Array.isArray(preview) ? under.filter((item) => !preview.includes(item)) : under;
  }

  position(x: number, y: number): Float64Array {
    this.check();
    return new Float64Array([x / PIXELS_PER_MM, (HEIGHT - y) / PIXELS_PER_MM]);
  }
}
