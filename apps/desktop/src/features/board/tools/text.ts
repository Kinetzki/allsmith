import type { BoardText } from "../../../shared/contract";
import { snapped } from "../../../shared/flat/grid";
import { type Hold, UPRIGHT } from "../../../shared/flat/hold";
import { placingTool } from "../../../shared/flat/placing";
import type { Answer, FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import { colorOf } from "../model/looks";
import { isOnBack, LETTERS, newText } from "../model/marks";
import type { OpenBoard } from "../model/open";
import { markLayer } from "./markLayer";

export interface Writing {
  /** As it was typed so far. */
  typed: string;
  hold: Hold;
}

export const NO_TEXT: Writing = { typed: "", hold: UPRIGHT };

/** Writes on the layer on top. On the back, words are written so that they can be read from there. */
export function textTool(
  { typed, hold }: Writing,
  open: OpenBoard,
  become: (next: Writing) => void,
  send: (text: BoardText) => Answer,
): FlatTool {
  const text = typed.trim();
  if (!text) return waitingFor("Type the text.");
  const { layer, hint } = markLayer(open);
  const turn = hold.degrees;
  const side = isOnBack(layer) ? "back" : "front";
  return placingTool({
    hint: `Click where the middle of the text goes. R turns it.${hint}`,
    hold,
    become: (next) => become({ typed, hold: next }),
    // Which side it is on follows from the layer.
    flipKey: false,
    placeAt: ({ at }) => snapped(at, open.grid),
    look: (at) => ({ words: [{ text, at, turn, side, isAbove: false, size: LETTERS, color: colorOf(layer) }] }),
    place: (at) => send(newText(layer, text, at, turn)),
    putAway: () => become(NO_TEXT),
  });
}
