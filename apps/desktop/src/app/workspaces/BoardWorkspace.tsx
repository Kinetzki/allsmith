import { useEffect } from "react";

import { BoardPane, BoardPanel, BoardToolbar, placeOfProblem, showProblem } from "../../features/board";
import { CheckedPanel, openTab } from "../../features/panels";
import type { Board, Project } from "../../shared/contract";
import { onDetailsWanted } from "../../shared/state/detailsRequest";
import { Layout } from "./Layout";

export function BoardWorkspace({ project, board }: { project: Project; board: Board }) {
  useEffect(() => onDetailsWanted(() => openTab("details")), []);
  return (
    <Layout
      toolbar={<BoardToolbar project={project} board={board} />}
      main={<BoardPane project={project} board={board} />}
      panel={
        <CheckedPanel
          item={{ type: "board", id: board.id }}
          placeOf={placeOfProblem}
          onShow={(problem) => showProblem(project, board, problem)}
        >
          <BoardPanel project={project} board={board} />
        </CheckedPanel>
      }
    />
  );
}
