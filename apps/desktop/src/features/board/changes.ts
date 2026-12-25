import type { BoardEdit, BoardId, ChangeOutcome, Command, Motion } from "../../shared/contract";
import type { Answer } from "../../shared/flat/tool";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { apply, moveOnBoard } from "../../shared/state/session";
import { isOpenDocument } from "../../shared/state/workspace";
import { editor } from "./editor";

/**
 * Sends what a tool did as one change. A refusal is shown over the board until something else is tried. `first` is what
 * the edits rely on, such as a footprint that the project does not have yet.
 */
export const change = (board: BoardId, edits: BoardEdit[], label: string, first: Command[] = []): Answer =>
  answerOf(board, (onAccepted) => apply([...first, { type: "edit_board", board, edits }], label, onAccepted));

export const move = (board: BoardId, items: string[], motion: Motion, label: string): Answer =>
  answerOf(board, (onAccepted) => moveOnBoard(board, items, motion, label, onAccepted));

function answerOf(
  board: BoardId,
  send: (onAccepted: (outcome: ChangeOutcome) => void) => Promise<unknown>,
): Answer {
  editor.set({ note: undefined });
  return new Promise((resolve) => {
    send((outcome) => resolve(revisionWith(board, outcome))).catch((cause: unknown) => {
      tellOverBoard(board, toFailure(cause));
      resolve(undefined);
    });
  });
}

/** Nothing when the board looks as before, because then no new picture will come. */
const revisionWith = (board: BoardId, { changed, revision }: ChangeOutcome): number | undefined =>
  changed.some((item) => item.type === "board" && item.id === board) ? revision : undefined;

/** Says over the board why something was refused, or where developers look when it is closed by now. */
export function tellOverBoard(board: BoardId, failure: Failure): void {
  if (isOpenDocument(board)) editor.set({ note: failure.message });
  else console.error("A change of a board that is closed by now has failed.", failure);
}
