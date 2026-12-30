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
  const remarks = result.left_out.length + result.to_check.length + result.not_judged.length;
  if ((remarks > 0 || result.done.length === 0) && isOpenDocument(board.id)) editor.set({ work: result });
}

/** The same without a form that could show why it was refused. */
export const workFromMenu = (open: OpenBoard, wish: Wish): void =>
  void work(open, wish).catch((cause: unknown) => tellOverBoard(open.board.id, toFailure(cause)));
