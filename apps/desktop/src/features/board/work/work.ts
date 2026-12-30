import type { BoardTool as Wish } from "../../../shared/contract";
import { toFailure } from "../../../shared/ipc/failure";
import { workOnBoard } from "../../../shared/state/session";
import { isOpenDocument } from "../../../shared/state/workspace";
import { tellOverBoard } from "../changes";
import { editor } from "../editor";
import type { OpenBoard } from "../model/open";

/** Lets the app do this with the board. What the board does not show by itself is told over it. A refusal is thrown. */
export async function work({ board }: OpenBoard, wish: Wish): Promise<void> {
  editor.set({ note: undefined, work: undefined });
  const result = await workOnBoard(board.id, wish);
  const { done, summary, left_out, to_check, not_judged } = result;
  const isTelling = done.length === 0 || [summary, left_out, to_check, not_judged].some((list) => list.length > 0);
  if (isTelling && isOpenDocument(board.id)) editor.set({ work: result });
}

/** The same without a form that could show why it was refused. */
export const workFromMenu = (open: OpenBoard, wish: Wish): void =>
  void work(open, wish).catch((cause: unknown) => tellOverBoard(open.board.id, toFailure(cause)));
