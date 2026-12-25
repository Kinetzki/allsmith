import type { TrackPreview, TrackRequest } from "../../../shared/contract";
import { aimAt } from "../../../shared/flat/marks";
import type { Answer, FlatTool, Spot } from "../../../shared/flat/tool";
import { sentence } from "../../../shared/ipc/failure";
import { colorOf, mistakeAt, viaStrokes } from "../model/looks";
import type { OpenBoard } from "../model/open";
import { copperLayer, isSameQuestion, type Question, requestAt } from "./copper";
import { Previews } from "./Previews";

export interface PlacingVia {
  /** Another one each time that the tool is chosen, so that late answers can tell that they no longer count. */
  choice: object;
  /** What the app said last. */
  preview: TrackPreview | undefined;
}

export const newVia = (): PlacingVia => ({ choice: {}, preview: undefined });

export interface ViaActions {
  follow(pointer: Spot): void;
  press(pointer: Spot): Answer;
}

/** Puts a via on what lies under the pointer, with its net. */
export function viaTool({ preview }: PlacingVia, open: OpenBoard, { follow, press }: ViaActions): FlatTool {
  const [problem] = preview?.problems ?? [];
  return {
    hint: problem ? sentence(problem.text) : hintFor(preview, open),
    look: (pointer) => {
      if (!preview || !pointer) return {};
      const { start, via, layer } = preview;
      const isFaulty = problem !== undefined;
      return {
        strokes: via ? viaStrokes(via, isFaulty) : [],
        aim: problem ? mistakeAt(problem.at, pointer.perPixel) : aimAt(start.at, pointer.perPixel, colorOf(layer)),
        hovered: (problem?.items.find((item) => item !== `via:${via?.id}`) ?? start.item) ?? undefined,
      };
    },
    follow,
    press,
  };
}

function hintFor(preview: TrackPreview | undefined, open: OpenBoard): string {
  if (preview && !preview.via) return "Copper leads through the board here already.";
  return `Click where the via goes.${preview?.net ? ` It joins ${preview.net}.` : ""}${copperLayer(open).hint}`;
}

export interface ViaApp {
  /** Nothing when another tool was chosen meanwhile. */
  get(): PlacingVia | undefined;
  set(next: PlacingVia): void;
  ask(open: OpenBoard, request: TrackRequest): Promise<TrackPreview>;
  lay(open: OpenBoard, preview: TrackPreview): Answer;
  fail(open: OpenBoard, cause: unknown): void;
}

export class ViaPlacer {
  private readonly previews: Previews<Question, TrackPreview>;

  constructor(private readonly app: ViaApp) {
    this.previews = new Previews<Question, TrackPreview>({
      ask: (question) => this.ask(question),
      isSame: isSameQuestion,
      show: (preview) => this.show(preview),
      fail: (cause, { open }) => app.fail(open, cause),
    });
  }

  actionsOn(open: OpenBoard): ViaActions {
    return {
      follow: (pointer) => this.previews.follow({ open, request: requestAt(open, pointer) }),
      press: (pointer) =>
        this.previews.pausedWhile(async () => {
          const preview = await this.previews.exactly({ open, request: requestAt(open, pointer) });
          if (!preview?.via || preview.problems.length > 0 || !this.app.get()) return undefined;
          this.show(undefined);
          const revision = await this.app.lay(open, preview);
          this.previews.outdate();
          return revision;
        }),
    };
  }

  private show(preview: TrackPreview | undefined): void {
    const state = this.app.get();
    if (state) this.app.set({ ...state, preview });
  }

  /** The app knows vias as a part of tracks: one that begins at the pointer and at once goes on on the other side. */
  private async ask({ open, request }: Question): Promise<TrackPreview> {
    const { start, layer } = await this.app.ask(open, request);
    const next_layer = layer === "B.Cu" ? "F.Cu" : "B.Cu";
    return this.app.ask(open, { ...request, start: start.at, pointer: start.at, layer, next_layer });
  }
}
