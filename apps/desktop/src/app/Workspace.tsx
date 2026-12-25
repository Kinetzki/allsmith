import type { ReactElement } from "react";

import type { Snapshot } from "../shared/contract";
import { assemblyOf, boardOf, circuitOf, drawingOf, partCopyOf, partOf } from "../shared/model/lookup";
import { type DocumentRef, useDocument } from "../shared/state/workspace";
import { AssemblyWorkspace } from "./workspaces/AssemblyWorkspace";
import { BoardWorkspace } from "./workspaces/BoardWorkspace";
import { CircuitWorkspace } from "./workspaces/CircuitWorkspace";
import { DrawingWorkspace } from "./workspaces/DrawingWorkspace";
import { Layout } from "./workspaces/Layout";
import { PartWorkspace } from "./workspaces/PartWorkspace";
import { ProjectPartWorkspace } from "./workspaces/ProjectPartWorkspace";

/** The open document with everything that belongs to it. */
export function Workspace({ snapshot }: { snapshot: Snapshot }) {
  const document = useDocument();
  return (
    (document && workspaceOf(snapshot, document)) ?? (
      <Layout main={<p className="ap-nothing">Add a part with the plus sign on the left to start modelling.</p>} />
    )
  );
}

/** Each document has its own key, so that nothing of one is left when another is opened. */
function workspaceOf(snapshot: Snapshot, document: DocumentRef): ReactElement | null {
  const { project } = snapshot;
  switch (document.type) {
    case "part": {
      const part = partOf(project, document);
      return part ? <PartWorkspace key={part.id} snapshot={snapshot} part={part} /> : null;
    }
    case "assembly": {
      const assembly = assemblyOf(project, document);
      return assembly ? <AssemblyWorkspace key={assembly.id} snapshot={snapshot} assembly={assembly} /> : null;
    }
    case "drawing": {
      const drawing = drawingOf(project, document);
      return drawing ? <DrawingWorkspace key={drawing.id} project={project} drawing={drawing} /> : null;
    }
    case "circuit": {
      const circuit = circuitOf(project, document);
      return circuit ? <CircuitWorkspace key={circuit.id} project={project} circuit={circuit} /> : null;
    }
    case "board": {
      const board = boardOf(project, document);
      return board ? <BoardWorkspace key={board.id} project={project} board={board} /> : null;
    }
    case "symbol":
    case "footprint": {
      const item = partCopyOf(project, document);
      return item ? <ProjectPartWorkspace key={document.id} project={project} item={item} /> : null;
    }
  }
}
