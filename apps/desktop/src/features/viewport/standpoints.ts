import type { BoardId } from "../../shared/contract";
import { createDocumentMemory } from "../../shared/state/documentMemory";
import type { Standpoint, StandpointMemory } from "./ViewportController";

/** Every pane begins with the whole board. */
const kept = createDocumentMemory<Standpoint>({ handedOn: false });

/** From where the pane has last seen a board. Nothing else is seen again as it was left. */
export function useStandpoint(board: BoardId | undefined): StandpointMemory | undefined {
  const last = kept.useValue(board ?? "");
  const keep = kept.useSet();
  return board === undefined ? undefined : { last, keep: (standpoint) => keep(board, standpoint) };
}
