import { directionOf, type Hold, UPRIGHT } from "../../../shared/flat/hold";
import { placingTool } from "../../../shared/flat/placing";
import type { FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import { endAt } from "../model/connections";
import { LETTER_HEIGHT, NET_NAME } from "../model/looks";
import type { ToolContext } from "./context";

export interface Naming {
  /** As it was typed so far. */
  typed: string;
  hold: Hold;
}

export const NO_NAME: Naming = { typed: "", hold: UPRIGHT };

/** Writes the name of a net at wires and pins. */
export function netNameTool({ typed, hold }: Naming, { open, become, send }: ToolContext<Naming>): FlatTool {
  const net = typed.trim();
  if (!net) return waitingFor("Type the name of the net.");
  const turn = directionOf(hold);
  return placingTool({
    hint: "Click where the name goes. R turns it.",
    hold,
    become: (next) => become({ typed, hold: next }),
    placeAt: (pointer) => endAt(open, pointer).at,
    look: (at, pointer) => ({
      hovered: endAt(open, pointer).item,
      words: [{ text: net, at, turn, isAbove: true, size: LETTER_HEIGHT, color: NET_NAME }],
    }),
    place: (at) => send([{ type: "add_labels", page: open.page.id, labels: [{ net, at, turn }] }], "Add net name"),
    putAway: () => become(NO_NAME),
  });
}
