import { toFailure } from "../../../shared/ipc/failure";
import { arrange, session, useSession } from "../../../shared/state/session";
import { isOpenDocument } from "../../../shared/state/workspace";
import { countsInWords, namesInWords } from "../../../shared/units/count";
import { tellOverBoard } from "../changes";
import { editor, useEditor } from "../editor";
import type { OpenBoard } from "../model/open";
import type { Wish } from "./wish";

/** What became of a suggestion. */
export interface Suggested {
  /** One sentence for each thing to know. */
  words: string[];
  /** References of all that found no room, because the sentence names only the first. */
  withoutRoom: string[];
  /** That of the project when this was told. */
  revision: number;
  /** Whether the places are the last thing that was changed. */
  canUndo: boolean;
}

/** The latest one. It is old news once something else has been changed. */
export function useSuggested(): Suggested | undefined {
  const suggested = useEditor((state) => state.suggested);
  const revision = useSession((state) => state.snapshot?.revision);
  return suggested?.revision === revision ? suggested : undefined;
}

/** Lets the app find places. That can take some seconds, in which the user goes on with other things. */
export async function suggestPlaces({ board }: OpenBoard, { components, locked }: Wish): Promise<void> {
  editor.set({ suggested: undefined, note: undefined });
  if (components?.length === 0) return tell([staying(locked)]);
  editor.set({ isPlacing: true });
  try {
    const { outcome, placed, without_room: withoutRoom } = await arrange(board.id, components);
    if (!isOpenDocument(board.id)) return;
    const hadPlace = board.placements.some(({ component }) => components?.includes(component));
    const words = [
      ...(placed > 0 ? [`${countsInWords([[placed, "component"]])} placed.`] : []),
      ...(withoutRoom.length > 0 ? [leftOut(withoutRoom, hadPlace)] : []),
      ...(locked.length > 0 ? [staying(locked)] : []),
    ];
    tell(words.length > 0 ? words : ["There was nothing to place."], withoutRoom, placed > 0 ? outcome.revision : undefined);
  } catch (cause) {
    tellOverBoard(board.id, toFailure(cause));
  } finally {
    editor.set({ isPlacing: false });
  }
}

/** `changedTo` is the revision with the new places. Somebody else can have changed something since. */
function tell(words: string[], withoutRoom: string[] = [], changedTo?: number): void {
  const revision = session.get().snapshot?.revision ?? 0;
  editor.set({ suggested: { words, withoutRoom, revision, canUndo: changedTo === revision } });
}

function leftOut(references: string[], hadPlace: boolean): string {
  const isOne = references.length === 1;
  const beside = isOne ? "It still lies beside the board." : "They still lie beside the board.";
  const there = isOne ? "It stays where it was." : "They stay where they were.";
  return `No room for ${namesInWords(references)}. ${hadPlace ? there : beside}`;
}

const staying = (references: string[]): string =>
  references.length === 1
    ? `${references[0]} is locked and stays where it is.`
    : `${namesInWords(references)} are locked and stay where they are.`;
