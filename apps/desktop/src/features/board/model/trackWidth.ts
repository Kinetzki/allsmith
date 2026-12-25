import type { BoardId } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";

const typed = createDocumentMemory<number | null>();

/** Of new tracks, in millimetres. Nothing as long as they take the one of their net class. */
export const useTrackWidth = (board: BoardId): number | null => typed.useValue(board) ?? null;
export const chooseTrackWidth = (board: BoardId, width: number | null) => typed.set(board, width);
