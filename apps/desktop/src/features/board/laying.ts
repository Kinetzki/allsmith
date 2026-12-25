import type { TrackPreview, TrackRequest } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { toFailure } from "../../shared/ipc/failure";
import { session, undo } from "../../shared/state/session";
import { change, tellOverBoard } from "./changes";
import { editor } from "./editor";
import { bringToTop } from "./layers/choice";
import type { OpenBoard } from "./model/open";
import { Tracker } from "./tools/Tracker";
import type { Tracking } from "./tools/track";
import { type PlacingVia, ViaPlacer } from "./tools/via";

const TRACK = "Draw track";

const ask = ({ board }: OpenBoard, request: TrackRequest) => backend.query.track(board.id, request);
const fail = ({ board }: OpenBoard, cause: unknown) => tellOverBoard(board.id, toFailure(cause));
const lay = ({ board }: OpenBoard, { tracks, via }: TrackPreview, label: string) =>
  change(board.id, [{ type: "lay", tracks, vias: via ? [via] : [] }], label);

const trackers = new WeakMap<object, Tracker>();
const viaPlacers = new WeakMap<object, ViaPlacer>();

/** The one that leads this track. */
export function trackerOf({ track }: Tracking): Tracker {
  const known = trackers.get(track);
  if (known) return known;
  const tracker = new Tracker({
    get: () => {
      const { tool } = editor.get();
      return tool.type === "track" && tool.doing.track === track ? tool.doing : undefined;
    },
    set: (doing) => editor.set({ tool: { type: "track", doing } }),
    ask,
    lay: (open, preview) => lay(open, preview, TRACK),
    takeBack,
    showLayer: ({ board }, layer) => bringToTop(board.id, layer),
    fail,
    tell: (note) => editor.set({ note }),
  });
  trackers.set(track, tracker);
  return tracker;
}

export function viaPlacerOf({ choice }: PlacingVia): ViaPlacer {
  const known = viaPlacers.get(choice);
  if (known) return known;
  const placer = new ViaPlacer({
    get: () => {
      const { tool } = editor.get();
      return tool.type === "via" && tool.doing.choice === choice ? tool.doing : undefined;
    },
    set: (doing) => editor.set({ tool: { type: "via", doing } }),
    ask,
    lay: (open, preview) => lay(open, preview, "Place via"),
    fail,
  });
  viaPlacers.set(choice, placer);
  return placer;
}

async function takeBack(open: OpenBoard): Promise<void> {
  const step = session.get().snapshot?.undo;
  if (step?.label !== TRACK || step.actor !== "user") {
    editor.set({ note: "Something else was changed since. Undo takes that back first." });
    return;
  }
  try {
    await undo();
  } catch (cause) {
    fail(open, cause);
  }
}
