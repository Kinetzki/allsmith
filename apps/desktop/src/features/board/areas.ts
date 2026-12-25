import type { Answer } from "../../shared/flat/tool";
import type { Vec2 } from "../../shared/geometry/vector";
import { backend } from "../../shared/ipc/backend";
import { toFailure } from "../../shared/ipc/failure";
import { change, tellOverBoard } from "./changes";
import { handOver } from "./drawing";
import { editor } from "./editor";
import { copperOn, KEEP_OUT, newArea, ringsOf, withRing } from "./model/areas";
import { draw } from "./model/edits";
import { netsOf, whyNoNet } from "./model/nets";
import { type OpenBoard, requestFor } from "./model/open";
import type { DrawingArea, FoundNet } from "./tools/area";
import { copperLayer } from "./tools/copper";
import type { Corner } from "./tools/reshape";

/** What can belong to a net. */
const CONDUCTS = /^(pad|track|via|area|drawing):/;

/** Asks for the net of something on the board, and shows it as soon as the app has answered. */
export function findNet(open: OpenBoard, item: string | undefined): FoundNet | undefined {
  if (!item || !CONDUCTS.test(item)) return undefined;
  const found: FoundNet = { answer: backend.query.nets(requestFor(open), [item]).then(([net]) => net ?? null) };
  found.answer.then(
    (name) => {
      const { tool } = editor.get();
      if (tool.type !== "area" || tool.doing.found !== found) return;
      editor.set({ tool: { ...tool, doing: { ...tool.doing, found: { ...found, name } } } });
    },
    (cause: unknown) => tellOverBoard(open.board.id, toFailure(cause)),
  );
  return found;
}

/** Makes the area that was drawn. The tool stays open for the next one of the same kind. */
export async function closeArea(open: OpenBoard, doing: DrawingArea, corners: Vec2[]): Answer {
  const { project, board } = open;
  const typed = doing.net.trim();
  const isCopper = doing.use === "copper";
  const note = isCopper ? whyNoNet(netsOf(project, board), typed) : undefined;
  if (note) {
    editor.set({ note });
    return undefined;
  }
  return handOver({ type: "area", doing: { ...doing, corners: [], found: undefined } }, async () => {
    try {
      const net = typed || ((await doing.found?.answer) ?? null);
      const area = newArea(isCopper ? copperOn(net) : KEEP_OUT, copperLayer(open).layer, corners);
      return await change(board.id, [draw({ areas: [area] })], isCopper ? "Draw copper area" : "Draw keep-out area");
    } catch (cause) {
      tellOverBoard(board.id, toFailure(cause));
      return undefined;
    }
  });
}

/** Gives a ring of an area other corners, unless somebody else has changed it since the user took hold of it. */
export function reshape({ board }: OpenBoard, { item, ring, before }: Corner, corners: Vec2[], label: string): Answer | void {
  const area = board.areas.find(({ id }) => `area:${id}` === item);
  if (!area || String(ringsOf(area)[ring]) !== String(before)) {
    editor.set({ note: "The area was changed meanwhile. Nothing was moved." });
    return;
  }
  return change(board.id, [draw({ areas: [withRing(area, ring, corners)] })], label);
}
