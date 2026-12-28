import { useState } from "react";

import type { Board, Project } from "../../../shared/contract";
import { ToolButton } from "../../../shared/ui";
import { IntoAssemblyDialog } from "./IntoAssemblyDialog";

/** Leads from a board to where it is seen among parts and other boards. */
export function IntoAssembly({ project, board }: { project: Project; board: Board }) {
  const [isAsking, setAsking] = useState(false);
  return (
    <>
      <ToolButton icon="assembly" label="Put into an assembly…" onClick={() => setAsking(true)} />
      {isAsking && <IntoAssemblyDialog project={project} board={board} onClose={() => setAsking(false)} />}
    </>
  );
}
