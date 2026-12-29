import type { CopperToOrder, Exported, ExportFormat, ExportTarget } from "../shared/contract";
import { copperOf } from "../shared/model/copper";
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
    copper: format === "jlcpcb" || format === "fabrication" ? copperToOrder(session, target, format) : null,
    too_fine: { total: 0, worst: [] },
  };
}

/** In ounces. The app knows that JLCPCB offers fewer of them for some layers. */
const WEIGHTS = [0.5, 1, 2, 2.5, 3.5, 4.5];

function copperToOrder({ project }: FakeSession, { id }: ExportTarget, format: ExportFormat): CopperToOrder | null {
  const board = project.boards.find((one) => one.id === id);
  if (!board) return null;
  const ordered = (thickness: number) => {
    const enough = WEIGHTS.find((ounces) => ounces * 0.035 >= thickness * 0.95);
    return { thickness, ounces: format === "jlcpcb" ? (enough ?? null) : null };
  };
  const { outer, inner } = copperOf(board);
  return { outer: ordered(outer), inner: board.copper_layers > 2 ? ordered(inner) : null };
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
