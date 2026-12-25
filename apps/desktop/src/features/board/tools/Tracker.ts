import type { TrackPreview, TrackRequest } from "../../../shared/contract";
import type { Answer, Spot } from "../../../shared/flat/tool";
import { sentence } from "../../../shared/ipc/failure";
import type { OpenBoard } from "../model/open";
import { isSameQuestion, type Question, requestAt } from "./copper";
import { Previews } from "./Previews";
import { newTrack, piecesOf, type TrackActions, type Tracking } from "./track";

export interface TrackingApp {
  /** Nothing when the track was put away or another tool was chosen meanwhile. */
  get(): Tracking | undefined;
  set(next: Tracking): void;
  ask(open: OpenBoard, request: TrackRequest): Promise<TrackPreview>;
  /** Lays the pieces, and shows why they are refused. */
  lay(open: OpenBoard, preview: TrackPreview): Answer;
  /** Takes back the last change if that was a track. */
  takeBack(open: OpenBoard): Promise<void>;
  /** Brings the layer to the top on which the track goes on. */
  showLayer(open: OpenBoard, layer: string): void;
  fail(open: OpenBoard, cause: unknown): void;
  tell(text: string): void;
}

/** What the user does with the pieces that lead to the pointer. */
interface Step {
  pointer: Spot;
  nextLayer?: string;
  /** The track ends at the pointer. */
  isLast?: boolean;
  /** The second press of a double click. */
  isSecond?: boolean;
}

/**
 * Leads one track over the board, and the next ones that are begun after it. What the user does is done in this order,
 * however long the app needs for it. A track that is put away takes its tracker with it.
 */
export class Tracker {
  private readonly previews: Previews<Question, TrackPreview>;
  private latest: Promise<unknown> = Promise.resolve();

  constructor(private readonly app: TrackingApp) {
    this.previews = new Previews<Question, TrackPreview>({
      ask: ({ open, request }) => app.ask(open, request),
      isSame: isSameQuestion,
      show: (preview, { request }) => {
        const state = this.app.get();
        // A question from before the last click can still be answered after it.
        if (state?.start === request.start && (state.layer ?? request.layer) === request.layer) this.change({ preview });
      },
      fail: (cause, { open }) => app.fail(open, cause),
    });
  }

  actionsOn(open: OpenBoard): TrackActions {
    return {
      follow: (pointer) => {
        const state = this.app.get();
        if (state && !state.leaving) this.previews.follow(questionFor(state, open, { pointer }));
      },
      press: (pointer, isSecond) => this.take(open, { pointer, isSecond }),
      finish: (pointer) => this.take(open, { pointer, isLast: true }),
      changeLayer: (pointer, nextLayer) => this.take(open, { pointer, nextLayer }),
      takeBack: () => this.inTurn(() => this.app.takeBack(open)),
    };
  }

  private take(open: OpenBoard, step: Step): Answer {
    return this.inTurn(async () => {
      const state = this.app.get();
      const preview = state && (await this.previews.exactly(questionFor(state, open, step)));
      // The user can have put the track away while the app was answering.
      if (!preview || !this.app.get()) return undefined;
      this.change({ leaving: undefined });
      return state.start ? this.goOn(open, state, preview, step) : this.begin(open, preview, step);
    });
  }

  private begin(open: OpenBoard, { start, layer }: TrackPreview, { isSecond }: Step): undefined {
    // The first press of this double click has ended a track here.
    if (isSecond) return;
    this.change({ start: start.at, layer, preview: undefined, laid: [] });
    this.app.showLayer(open, layer);
  }

  private async goOn(open: OpenBoard, state: Tracking, preview: TrackPreview, step: Step): Answer {
    const { track, bend, start, layer, laid } = state;
    const { nextLayer, isLast, isSecond } = step;
    const [problem] = preview.problems;
    // Those of a via are not shown by the pieces that follow the pointer.
    if (problem && nextLayer) this.app.tell(sentence(problem.text));
    if (problem || !start || !layer) return undefined;
    const items = piecesOf(preview);
    const isDone = nextLayer === undefined && (isLast || isSecond || preview.end.item !== null || items.length === 0);
    const goingOn = { start: preview.end.at, layer: nextLayer ?? layer, preview: undefined };
    this.change(isDone ? { ...newTrack(bend), track } : goingOn);
    if (nextLayer) this.app.showLayer(open, nextLayer);
    if (items.length === 0) return undefined;

    const revision = await this.app.lay(open, preview);
    this.previews.outdate();
    if (revision === undefined) this.change({ start, layer, laid });
    else if (!isDone) this.change({ laid: [...laid, { items, start, layer, revision }] });
    return revision;
  }

  private change(change: Partial<Tracking>): void {
    const state = this.app.get();
    if (state) this.app.set({ ...state, ...change });
  }

  private inTurn<T>(run: () => Promise<T>): Promise<T> {
    const answer = this.latest.then(() => this.previews.pausedWhile(run));
    this.latest = answer.catch(() => undefined);
    return answer;
  }
}

function questionFor(state: Tracking, open: OpenBoard, { pointer, nextLayer }: Pick<Step, "pointer" | "nextLayer">): Question {
  const { start, layer, bend } = state;
  const request = requestAt(open, pointer);
  return { open, request: { ...request, start, layer: layer ?? request.layer, next_layer: nextLayer ?? null, bend } };
}
