import type { BoardFigures, BoardId } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useSession } from "../../../shared/state/session";
import { type Reply, useReply } from "../../../shared/state/useReply";

/** A board in numbers, counted again after every change. Nothing is counted without a board. */
export function useBoardFigures(board: BoardId | undefined): Reply<BoardFigures> | undefined {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  return useReply(board && `${revision} ${board}`, () => backend.query.boardFigures(board ?? ""));
}
