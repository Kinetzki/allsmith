import type { ReactNode } from "react";

import type { Board, Project } from "../../shared/contract";
import { Button } from "../../shared/ui";
import { openSettings } from "./editor";
import { hasEdge } from "./model/edge";

/** What to begin with on a board that has no edge yet. */
export const edgeHint = (project: Project, board: Board): ReactNode =>
  hasEdge(project, board) ? undefined : (
    <>
      This board has no edge yet. <Button onClick={() => openSettings("edge")}>Set the edge…</Button>
    </>
  );
