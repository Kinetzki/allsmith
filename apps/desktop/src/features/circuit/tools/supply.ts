import { type Hold, turnOf, UPRIGHT } from "../../../shared/flat/hold";
import { placingTool } from "../../../shared/flat/placing";
import type { FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import { endAt } from "../model/connections";
import type { SupplyKind } from "../model/supplies";
import type { ToolContext } from "./context";
import { type SymbolPicture, symbolAt } from "./inHand";

export interface Supplying {
  /** Nothing until one is chosen. */
  kind: SupplyKind | undefined;
  hold: Hold;
}

export const NO_SUPPLY: Supplying = { kind: undefined, hold: UPRIGHT };

/** Puts supply symbols such as GND at wires and pins. */
export function supplyTool(
  { kind, hold }: Supplying,
  { open, become, send }: ToolContext<Supplying>,
  picture: SymbolPicture | undefined,
): FlatTool {
  if (!kind) return waitingFor("Choose a supply symbol.");
  const { symbol, net } = kind;
  return placingTool({
    hint: `Click where ${net} goes. R turns it, X mirrors it.`,
    hold,
    become: (next) => become({ kind, hold: next }),
    placeAt: (pointer) => endAt(open, pointer).at,
    look: (at, pointer) => ({
      hovered: endAt(open, pointer).item,
      ...symbolAt(at, hold, picture, pointer.perPixel),
    }),
    place: (at) => {
      const supply = { symbol, net, at, turn: turnOf(hold), mirrored: hold.mirrored };
      return send([{ type: "add_supplies", page: open.page.id, supplies: [supply] }], "Add supply symbol");
    },
    putAway: () => become(NO_SUPPLY),
  });
}
