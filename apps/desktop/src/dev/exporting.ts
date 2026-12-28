import type { Exported, ExportFormat, ExportTarget } from "../shared/contract";
import { boxesIn, standInsIn } from "./assemblyBodies";
import type { FakeSession } from "./fakeSession";
import { find } from "./lists";

/** What the app writes when the user keeps the name that the dialog proposes, more or less. */
export function exportedInto(folder: string, session: FakeSession, target: ExportTarget, format: ExportFormat): Exported {
  const { project, loading } = session;
  const model = target.type === "model" ? target.id : undefined;
  const boxes = model?.type === "assembly" ? boxesIn(project, find(project.assemblies, model.id), loading) : [];
  return {
    path: `${folder}\\${nameFor(target, format)}`,
    unknown_heights: boxes.filter(({ is_height_known }) => !is_height_known),
    boxes: standInsIn(boxes),
    left_out: [],
    without_number: format === "jlcpcb" ? withoutNumber(session, target) : [],
  };
}

function withoutNumber({ project }: FakeSession, { id }: ExportTarget): string[] {
  const circuit = project.circuits.find((one) => one.id === project.boards.find((board) => board.id === id)?.circuit);
  return (circuit?.components ?? []).filter(({ fields }) => !fields["LCSC Part #"]).map(({ reference }) => reference);
}

function nameFor({ type }: ExportTarget, format: ExportFormat): string {
  if (format === "kicad") return "Blinker";
  if (format === "fabrication") return "board.zip";
  if (format === "jlcpcb") return "board JLCPCB";
  return type === "circuit" ? "schematic.pdf" : "bracket.step";
}
