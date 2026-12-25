import { snapped } from "../../../shared/flat/grid";
import { directionOf, type Hold, UPRIGHT } from "../../../shared/flat/hold";
import { placingTool } from "../../../shared/flat/placing";
import type { FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import { LETTER_HEIGHT, TEXT } from "../model/looks";
import { GRID } from "../model/open";
import type { ToolContext } from "./context";

export interface Writing {
  /** As it was typed so far. */
  typed: string;
  hold: Hold;
}

export const NO_TEXT: Writing = { typed: "", hold: UPRIGHT };

/** Writes something on the page that means nothing for the circuit. */
export function textTool({ typed, hold }: Writing, { open, become, send }: ToolContext<Writing>): FlatTool {
  const text = typed.trim();
  if (!text) return waitingFor("Type the text.");
  const turn = directionOf(hold);
  return placingTool({
    hint: "Click where the text goes. R turns it.",
    hold,
    become: (next) => become({ typed, hold: next }),
    placeAt: ({ at }) => snapped(at, GRID),
    look: (at) => ({ words: [{ text, at, turn, isAbove: false, size: LETTER_HEIGHT, color: TEXT }] }),
    place: (at) => send([{ type: "add_texts", page: open.page.id, texts: [{ text, at, turn, size: null }] }], "Add text"),
    putAway: () => become(NO_TEXT),
  });
}
