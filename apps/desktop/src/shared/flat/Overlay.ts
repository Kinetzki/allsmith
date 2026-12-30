import type { FlatRenderer } from "../renderer/types";
import type { Answer, Carried, Look, Stroke, Words } from "./tool";

type Layer = Pick<FlatRenderer, "setPreview" | "lift" | "copy" | "placePreview" | "clearPreview" | "setGuides">;

/** Something that was dropped and waits for the picture that has it. */
interface Dropped {
  look: Look;
  /** Missing until the change is accepted. */
  revision: number | undefined;
}

const NO_WORDS: Words[] = [];

/**
 * What lies over the picture: what the open tool shows, and whatever was dropped until the picture itself shows
 * it. The renderer carries only one thing at a time, so that what was dropped first goes before the others.
 */
export class Overlay {
  /** Drawn by whoever listens, because the renderer writes no words of its own. */
  words = NO_WORDS;
  private current: Look = {};
  private dropped: Dropped[] = [];
  private shownRevision = 0;
  private carried: Carried["what"] | undefined;
  private hasStrokes = false;

  /** `onChange` is told after every change of what is drawn. */
  constructor(
    private readonly layer: () => Layer | undefined,
    private readonly onChange: () => void,
  ) {}

  show(look: Look): void {
    this.current = look;
    this.draw();
  }

  /** Keeps a look until the picture has what was done with it, or lets go of it at once when nothing was done. */
  keep(look: Look, answer: Answer): void {
    const dropped: Dropped = { look, revision: undefined };
    this.dropped.push(dropped);
    void answer.then((revision) => {
      dropped.revision = revision;
      if (revision === undefined || revision <= this.shownRevision) this.letGo((other) => other === dropped);
    });
  }

  /** The picture now shows this revision of the project or a later one. */
  follow(revision: number): void {
    this.shownRevision = revision;
    this.letGo((dropped) => dropped.revision !== undefined && dropped.revision <= revision);
  }

  /** No new picture will come, so that nothing can wait for one. */
  giveUp(): void {
    this.letGo(() => true);
  }

  /** Another page or board is opened. The renderer has already forgotten everything. */
  forget(): void {
    this.current = {};
    this.dropped = [];
    this.shownRevision = 0;
    this.carried = undefined;
    this.hasStrokes = false;
    this.words = NO_WORDS;
  }

  private letGo(isMeant: (dropped: Dropped) => boolean): void {
    const kept = this.dropped.filter((dropped) => !isMeant(dropped));
    if (kept.length === this.dropped.length) return;
    this.dropped = kept;
    this.draw();
  }

  private draw(): void {
    const layer = this.layer();
    if (!layer) return;
    const looks = [...this.dropped.map(({ look }) => look), this.current];
    this.carry(layer, looks.find(({ carried }) => carried)?.carried);
    this.drawStrokes(layer, [...looks.flatMap(({ strokes = [] }) => strokes), ...(this.current.aim ?? [])]);
    this.words = looks.some(({ words }) => words?.length) ? looks.flatMap(({ words = [] }) => words) : NO_WORDS;
    this.onChange();
  }

  private carry(layer: Layer, carried: Carried | undefined): void {
    if (this.carried !== carried?.what) {
      if (this.carried) layer.clearPreview();
      this.carried = carried?.what;
      if (carried) showPreview(layer, carried);
    }
    if (!carried) return;
    const { by, hold, around } = carried;
    layer.placePreview(...by, hold.degrees, hold.mirrored, ...around);
  }

  private drawStrokes(layer: Layer, strokes: Stroke[]): void {
    if (strokes.length === 0 && !this.hasStrokes) return;
    this.hasStrokes = strokes.length > 0;
    const groups = byColor(strokes);
    layer.setGuides(
      new Uint8Array(groups.flatMap(([first]) => [...(first?.color ?? [])])),
      new Uint32Array(groups.map(({ length }) => length)),
      new Float32Array(groups.flat().flatMap(({ from, to, width }) => [...from, ...to, width])),
    );
  }
}

/** Whatever is carried can be dropped without a picture of it, too. */
function showPreview(layer: Layer, { what, isCopy }: Carried): void {
  if (Array.isArray(what)) return isCopy ? layer.copy(what) : layer.lift(what);
  try {
    layer.setPreview(what);
  } catch (cause) {
    console.error("What follows the pointer cannot be shown.", cause);
  }
}

function byColor(strokes: Stroke[]): Stroke[][] {
  const groups = new Map<string, Stroke[]>();
  for (const stroke of strokes) {
    const color = stroke.color.join();
    const group = groups.get(color);
    if (group) group.push(stroke);
    else groups.set(color, [stroke]);
  }
  return [...groups.values()];
}
