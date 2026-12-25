import type { Bend, Point, TrackPreview } from "../../../shared/contract";
import { aimAt } from "../../../shared/flat/marks";
import type { Answer, FlatTool, Look, Spot } from "../../../shared/flat/tool";
import { sentence } from "../../../shared/ipc/failure";
import { layerKeys } from "../layers/keys";
import { copperOf } from "../layers/stack";
import { colorOf, mistakeAt, trackStroke, viaStrokes } from "../model/looks";
import type { OpenBoard } from "../model/open";
import { copperLayer } from "./copper";

export interface Tracking {
  /** Another one after a track was put away, so that late answers can tell that they no longer count. */
  track: object;
  /** Where the next pieces begin, once there was a click. */
  start: Point | null;
  /** On which layer they go on. */
  layer: string | null;
  bend: Bend;
  /** What the app said last. It stays until the next answer, so that it follows the pointer without a gap. */
  preview: TrackPreview | undefined;
  /** Where the user wants to go on on another layer, and still has to say on which. */
  leaving: Spot | undefined;
  /** What was laid of this track, from the first click to the last. */
  laid: Laid[];
}

/** The pieces of one click, and what it was like before them. */
interface Laid {
  items: string[];
  start: Point;
  layer: string;
  /** The project has the pieces from this revision on. */
  revision: number;
}

export const newTrack = (bend: Bend = "straight"): Tracking => ({
  track: {},
  start: null,
  layer: null,
  bend,
  preview: undefined,
  leaving: undefined,
  laid: [],
});

/** What can be done with the track in the hand. Each of them asks the app first what lies at this place. */
export interface TrackActions {
  follow(pointer: Spot): void;
  press(pointer: Spot, isSecond: boolean): Answer;
  finish(pointer: Spot): Answer;
  /** Goes on on another layer, through a via where one is needed. */
  changeLayer(pointer: Spot, layer: string): Answer;
  takeBack(): Promise<void>;
}

type Become = (next: Tracking) => void;

/** Leads tracks from click to click, as the app proposes them. */
export function trackTool(state: Tracking, open: OpenBoard, become: Become, actions: TrackActions): FlatTool {
  const { start, layer, bend, preview, leaving, laid } = state;
  const putAway = () => become(newTrack(bend));
  const stay = () => become({ ...state, leaving: undefined });
  const flip = () => become({ ...state, bend: bend === "straight" ? "diagonal" : "straight" });
  const goTo = (next: string, pointer: Spot | undefined) => {
    if (pointer && next !== layer) return actions.changeLayer(pointer, next);
  };
  const others = copperOf(open.board).filter((other) => other !== layer);
  const leave = (pointer: Spot | undefined) => {
    const [only, ...more] = others;
    if (!pointer || !only) return;
    if (more.length === 0) return goTo(only, pointer);
    become({ ...state, leaving: pointer });
  };

  return {
    hint: hintFor(state, open),
    look: (pointer) => lookOf(preview, start !== null, pointer?.perPixel ?? 0),
    follow: actions.follow,
    press: leaving ? stay : actions.press,
    keys: {
      "/": flip,
      // On many keyboards the slash needs Shift.
      "shift+/": flip,
      ...(start && {
        ...layerKeys(open.board, layer, goTo),
        v: leave,
        Enter: (pointer) => pointer && actions.finish(pointer),
        Escape: leaving ? stay : putAway,
        Backspace: () => (laid.length > 0 ? void actions.takeBack() : putAway()),
      }),
    },
  };
}

function hintFor({ start, preview, leaving }: Tracking, open: OpenBoard): string {
  if (leaving) return "Choose the layer on which it goes on.";
  if (!start) return `Click where the track begins.${copperLayer(open).hint}`;
  const [problem] = preview?.problems ?? [];
  if (problem) return sentence(problem.text);
  return "Click a pad, a via or a track to end it. V changes the layer, / bends it the other way.";
}

/** Before the first click only the place where it would begin. */
function lookOf(preview: TrackPreview | undefined, isBegun: boolean, perPixel: number): Look {
  if (!preview) return {};
  const { start, end, layer, tracks, via, problems } = preview;
  if (!isBegun) return { hovered: start.item ?? undefined, aim: aimAt(start.at, perPixel, colorOf(layer)) };
  const [problem] = problems;
  const isFaulty = problem !== undefined;
  return {
    strokes: [...tracks.map((track) => trackStroke(track, isFaulty)), ...(via ? viaStrokes(via, isFaulty) : [])],
    aim: problem ? mistakeAt(problem.at, perPixel) : aimAt(end.at, perPixel, colorOf(layer)),
    hovered: (problem ? problem.items.find((item) => !piecesOf(preview).includes(item)) : end.item) ?? undefined,
  };
}

/** What new copper is called as soon as it is laid. */
export const piecesOf = ({ tracks, via }: TrackPreview): string[] => [
  ...tracks.map(({ id }) => `track:${id}`),
  ...(via ? [`via:${via.id}`] : []),
];

/** Goes back to before those pieces that are gone, whether the user took them back or somebody deleted them. */
export function withoutLostPieces(state: Tracking, has: (item: string) => boolean, revision: number): Tracking {
  let { start, layer } = state;
  const laid = [...state.laid];
  for (let last = laid.at(-1); last && last.revision <= revision && !last.items.some(has); last = laid.at(-1)) {
    ({ start, layer } = last);
    laid.pop();
  }
  return laid.length === state.laid.length ? state : { ...state, start, layer, laid, preview: undefined, leaving: undefined };
}
