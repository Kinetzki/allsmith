import { showComponent, turnFlat } from "../../features/board";
import { AssemblyTaskPanel, AssemblyToolbar, AssemblyTree } from "../../features/panels";
import { ViewportPane } from "../../features/viewport";
import { BoxesLine } from "../../shared/boxes/Boxes";
import type { Assembly, BoardId, Snapshot } from "../../shared/contract";
import { openDocument } from "../../shared/state/workspace";
import type { Contents } from "./Layout";

export function assemblyContents(snapshot: Snapshot, assembly: Assembly): Contents {
  const { project } = snapshot;
  const state = snapshot.assemblies[assembly.id];
  const showOnBoard = (id: BoardId, item: string) => {
    const board = project.boards.find((one) => one.id === id);
    if (!board) return;
    openDocument({ type: "board", id });
    turnFlat(id);
    showComponent(project, board, item);
  };
  return {
    toolbar: <AssemblyToolbar project={project} assembly={assembly} />,
    tree: <AssemblyTree project={project} assembly={assembly} state={state} />,
    main: (
      <div className="ap-lined">
        <BoxesLine model={{ type: "assembly", id: assembly.id }} />
        <ViewportPane
          document={{ type: "assembly", id: assembly.id }}
          emptyHint={assembly.instances.length === 0 ? "Insert a part or a board to start." : undefined}
        />
      </div>
    ),
    panel: <AssemblyTaskPanel project={project} assembly={assembly} state={state} onShowOnBoard={showOnBoard} />,
  };
}
