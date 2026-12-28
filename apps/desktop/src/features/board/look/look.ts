import { useEffect, useRef } from "react";

import type { BoardId, BoardLook } from "../../../shared/contract";
import type { PaneId } from "../../../shared/model/paneLayout";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import { itemSelection } from "../../../shared/state/itemSelection";

/** What a tool says that rests, because in 3D a board is only looked at. */
export const RESTS = "Switch to 2D to draw";

const USUAL: BoardLook = "2d";

const kept = createDocumentMemory<BoardLook>();

/** Whether the pane shows a board in 3D. What stands in no pane, such as the tools, is about the active one. */
export const useIsInSpace = (board: BoardId): boolean => kept.useValue(board) === "3d";

export const lookIn = (pane: PaneId, board: BoardId): BoardLook => kept.get(board, pane) ?? USUAL;

/** In the active pane. */
export function turnBoard(board: BoardId, look: BoardLook): void {
  forgetPlace();
  kept.set(board, look);
}

/** For whatever needs the flat picture, such as a place on it. */
export const turnFlat = (board: BoardId) => kept.set(board, "2d");

/** The picture comes back as it was left, and not at what was chosen from a list since. */
const forgetPlace = () => itemSelection.set({ sought: null });

/**
 * How the pane shows a board. `place` belongs to the element around the picture: one that goes takes the focus with it,
 * so the one that comes gets it and hears the keys.
 */
export function useBoardLook(board: BoardId) {
  const look = kept.useValue(board) ?? USUAL;
  const keep = kept.useSet();
  const place = useRef<HTMLDivElement>(null);
  const hadFocus = useRef(false);

  useEffect(() => {
    if (hadFocus.current) place.current?.querySelector<HTMLElement>("[role=application]")?.focus();
    hadFocus.current = false;
  }, [look]);

  return {
    look,
    place,
    turnTo: (next: BoardLook) => {
      if (next === look) return;
      hadFocus.current = place.current?.contains(document.activeElement) ?? false;
      forgetPlace();
      keep(board, next);
    },
  };
}
