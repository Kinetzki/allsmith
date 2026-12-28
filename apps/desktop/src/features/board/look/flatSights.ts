import type { BoardId } from "../../../shared/contract";
import type { Sight, SightMemory } from "../../../shared/flat/FlatController";
import { createDocumentMemory } from "../../../shared/state/documentMemory";

/** Every pane begins with the whole board. */
const kept = createDocumentMemory<Sight | undefined>({ handedOn: false });

/** What the pane has last seen of the flat picture of a board. */
export function useFlatSight(board: BoardId): SightMemory {
  const last = kept.useValue(board);
  const keep = kept.useSet();
  return { last, keep: (sight) => keep(board, sight) };
}
