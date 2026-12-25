import { useMemo } from "react";

import type { Board, Project } from "../../shared/contract";
import { useLayers } from "./layers/choice";
import { useGrid } from "./model/grid";
import type { OpenBoard } from "./model/open";
import { useTrackWidth } from "./model/trackWidth";

/** The board as the user sees it and works on it. */
export function useOpenBoard(project: Project, board: Board): OpenBoard {
  const { view } = useLayers(project, board);
  const grid = useGrid(board.id);
  const trackWidth = useTrackWidth(board.id);
  return useMemo(() => ({ project, board, view, grid, trackWidth }), [project, board, view, grid, trackWidth]);
}
