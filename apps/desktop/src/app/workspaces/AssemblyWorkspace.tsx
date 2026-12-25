import { showComponent } from "../../features/board";
import { AssemblyTaskPanel, AssemblyToolbar, AssemblyTree, BoxesLine } from "../../features/panels";
import { ViewportPane } from "../../features/viewport";
import type { Assembly, BoardId, Snapshot } from "../../shared/contract";
import { openDocument } from "../../shared/state/workspace";
import { Layout } from "./Layout";

export function AssemblyWorkspace({ snapshot, assembly }: { snapshot: Snapshot; assembly: Assembly }) {
  const { project } = snapshot;
  const state = snapshot.assemblies[assembly.id];
  const showOnBoard = (id: BoardId, item: string) => {
    const board = project.boards.find((one) => one.id === id);
    if (!board) return;
    openDocument({ type: "board", id });
    showComponent(project, board, item);
  };
  return (
    <Layout
      toolbar={<AssemblyToolbar project={project} assembly={assembly} />}
      tree={<AssemblyTree project={project} assembly={assembly} state={state} />}
      main={
        <div className="ap-lined">
          <BoxesLine />
          <ViewportPane
            document={{ type: "assembly", id: assembly.id }}
            emptyHint={assembly.instances.length === 0 ? "Insert a part to start." : undefined}
          />
        </div>
      }
      panel={<AssemblyTaskPanel project={project} assembly={assembly} state={state} onShowOnBoard={showOnBoard} />}
    />
  );
}
