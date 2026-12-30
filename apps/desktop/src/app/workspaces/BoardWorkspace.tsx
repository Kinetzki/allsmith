import { useEffect } from "react";

import { BoardPane, BoardPanel, BoardToolbar, BoardTree, placeOfProblem, showProblem } from "../../features/board";
import { CheckedPanel, openTab } from "../../features/panels";
import { ViewportPane } from "../../features/viewport";
import type { Board, Project } from "../../shared/contract";
import { CounterpartContext } from "../../shared/flat/Counterpart";
import { onDetailsWanted } from "../../shared/state/detailsRequest";
import { circuitFor } from "./counterparts";
import type { Contents } from "./Layout";

interface BoardProps {
  project: Project;
  board: Board;
}

export const boardContents = (project: Project, board: Board): Contents => ({
  toolbar: <BoardToolbar project={project} board={board} />,
  tree: <BoardTree project={project} board={board} />,
  main: (
    <BoardPane
      project={project}
      board={board}
      inSpace={(over) => <ViewportPane document={{ type: "board", id: board.id }} {...over} />}
    />
  ),
  panel: <CheckedBoardPanel project={project} board={board} />,
});

function CheckedBoardPanel({ project, board }: BoardProps) {
  useEffect(() => onDetailsWanted(() => openTab("details")), []);
  return (
    <CheckedPanel
      item={{ type: "board", id: board.id }}
      placeOf={placeOfProblem}
      onShow={(problem) => showProblem(project, board, problem)}
    >
      <CounterpartContext value={circuitFor(project, board)}>
        <BoardPanel project={project} board={board} />
      </CounterpartContext>
    </CheckedPanel>
  );
}
