import type { Snapshot } from "../../shared/contract";
import { assemblyOf, boardOf, circuitOf, drawingOf, partCopyOf, partOf } from "../../shared/model/lookup";
import type { DocumentRef } from "../../shared/state/workspace";
import { assemblyContents } from "./AssemblyWorkspace";
import { boardContents } from "./BoardWorkspace";
import { circuitContents } from "./CircuitWorkspace";
import { drawingContents } from "./DrawingWorkspace";
import type { Contents } from "./Layout";
import { partContents } from "./PartWorkspace";
import { projectPartContents } from "./ProjectPartWorkspace";

/** Nothing when the document is gone. */
export function contentsOf(snapshot: Snapshot, document: DocumentRef): Contents | undefined {
  const { project } = snapshot;
  switch (document.type) {
    case "part": {
      const part = partOf(project, document);
      return part && partContents(snapshot, part);
    }
    case "assembly": {
      const assembly = assemblyOf(project, document);
      return assembly && assemblyContents(snapshot, assembly);
    }
    case "drawing": {
      const drawing = drawingOf(project, document);
      return drawing && drawingContents(project, drawing);
    }
    case "circuit": {
      const circuit = circuitOf(project, document);
      return circuit && circuitContents(project, circuit);
    }
    case "board": {
      const board = boardOf(project, document);
      return board && boardContents(project, board);
    }
    case "symbol":
    case "footprint": {
      const item = partCopyOf(project, document);
      return item && projectPartContents(project, item);
    }
    case "simulation_model":
      return undefined;
  }
}
