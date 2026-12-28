import { useEffect, useRef } from "react";

import type { BoardId } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";

export type BoardLook = "2D" | "3D";

const kept = createDocumentMemory<BoardLook>();

/**
 * How the pane shows a board. `place` belongs to the element around the picture: one that goes takes the focus with it,
 * so the one that comes gets it and hears the keys.
 */
export function useBoardLook(board: BoardId) {
  const look = kept.useValue(board) ?? "2D";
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
      keep(board, next);
    },
  };
}
