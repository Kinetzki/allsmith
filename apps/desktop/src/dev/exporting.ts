import type {
  CopperToOrder,
  Exported,
  ExportedAll,
  ExportFormat,
  ExportItem,
  ExportTarget,
  JlcpcbKind,
  Project,
} from "../shared/contract";
import { compareNames } from "../shared/flat/listing";
import { copperOf } from "../shared/model/copper";
import { memberId } from "../shared/model/members";
import { boxesIn, standInsIn } from "./assemblyBodies";
import type { FakeSession } from "./fakeSession";
import { find } from "./lists";
import { standingOn } from "./standing";

/** What the app writes when the user keeps the name that the dialog proposes, more or less. */
export function exportedInto(
  folder: string,
  session: FakeSession,
  target: ExportTarget,
  format: ExportFormat,
  name = nameFor(target, format),
): Exported {
  const { project, loading } = session;
  const model = target.type === "model" ? target.id : undefined;
  const boxes = model?.type === "assembly" ? boxesIn(project, find(project.assemblies, model.id), loading) : [];
  const kinds = format === "jlcpcb" ? jlcpcbKinds(project, target.id as string) : [];
  const references = (of: JlcpcbKind[], isSoldered: boolean) =>
    of.flatMap(({ parts }) => parts.filter(({ is_soldered }) => is_soldered === isSoldered).map(({ reference }) => reference));
  const placed = model?.type === "assembly" ? find(project.assemblies, model.id).instances : [];
  const switched_off = project.parts
    .filter(({ id }) => id === model?.id || placed.some((member) => memberId(member) === id))
    .flatMap(({ name: part, features }) => features.filter(({ off }) => off).map((step) => ({ part, feature: step.name })));
  return {
    path: `${folder}\\${name}`,
    unknown_heights: boxes.filter(({ is_height_known }) => !is_height_known),
    boxes: standInsIn(boxes),
    left_out: [],
    without_number: references(kinds.filter(({ number }) => number === null), true).toSorted(compareNames),
    by_hand: references(kinds, false).toSorted(compareNames),
    copper: format === "jlcpcb" || format === "fabrication" ? copperToOrder(session, target, format) : null,
    too_fine: { total: 0, worst: [] },
    switched_off,
  };
}

/** A file or a folder for each. The app also sees to it that no two have the same name. */
export function exportedAllInto(folder: string, session: FakeSession, items: ExportItem[], format: ExportFormat): ExportedAll {
  const { parts, boards } = session.project;
  const exported = items.map((item) =>
    item.type === "part"
      ? exportedInto(folder, session, { type: "model", id: item }, format, `${find(parts, item.id).name}.stl`)
      : exportedInto(folder, session, item, format, `${find(boards, item.id).name}${format === "jlcpcb" ? " JLCPCB" : ".zip"}`),
  );
  return { folder, exported };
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

/** The app also finds the order number in fields with other names. */
export function jlcpcbKinds(project: Project, board: string): JlcpcbKind[] {
  const kinds = new Map<string, JlcpcbKind>();
  const standing = standingOn(project, find(project.boards, board));
  for (const { name, owner, footprint } of standing.toSorted((a, b) => compareNames(a.owner.reference, b.owner.reference))) {
    const { reference, value, fitted, presence, fields } = owner;
    if (!footprint || !fitted || !presence.in_bill || reference === "" || reference.includes("**")) continue;
    const number = fields?.["LCSC Part #"] ?? null;
    const key = JSON.stringify([value, footprint.name, number]);
    const kind = kinds.get(key) ?? { value, package: footprint.name, number, parts: [] };
    kind.parts.push({ item: name, reference, is_soldered: presence.in_placement });
    kinds.set(key, kind);
  }
  return [...kinds.values()];
}

function nameFor({ type }: ExportTarget, format: ExportFormat): string {
  if (format === "kicad") return "Blinker";
  if (format === "fabrication") return "board.zip";
  if (format === "jlcpcb") return "board JLCPCB";
  return type === "circuit" ? "schematic.pdf" : "bracket.step";
}
