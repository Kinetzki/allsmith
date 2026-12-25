import type { BoardEdit, BoardId } from "../../shared/contract";
import { fieldReason, toFailure } from "../../shared/ipc/failure";
import { itemSelection } from "../../shared/state/itemSelection";
import { apply } from "../../shared/state/session";
import { tellOverBoard } from "./changes";
import { editor } from "./editor";

/** Sends what was typed or ticked. Resolves to why it was refused, for the field that it comes from. */
export async function correct(board: BoardId, edits: BoardEdit[], label: string): Promise<string | undefined> {
  const before = placeOfField();
  editor.set({ note: undefined });
  try {
    await apply([{ type: "edit_board", board, edits }], label);
    return undefined;
  } catch (cause) {
    const failure = toFailure(cause);
    if (placeOfField() === before) return fieldReason(failure);
    // The field is gone, because something else was selected or the setup was closed right after.
    tellOverBoard(board, failure);
    return undefined;
  }
}

const placeOfField = (): string =>
  editor.get().settings === undefined ? itemSelection.get().selected.join(" ") : "setup";
