import type {
  Assembly,
  DimensionTarget,
  Drawing,
  DrawingView,
  InstanceId,
  Leader,
  Note,
  PartNumber,
  PartNumbers,
  Project,
  RenderedNote,
  RenderedPartsList,
  SheetCell,
} from "../shared/contract";
import type { Vec2 } from "../shared/geometry/vector";
import { memberId } from "../shared/model/members";
import { billOf } from "./members";

const LETTER = 3.5;
const ROW_PITCH = 5.6;
const RADIUS = 4.5;
const GONE = "the referenced shape no longer exists";

/** `centre` is what its place counts from, and `find` gives the middle of an edge as long as there is one. */
export function renderNote(
  { id, at: [x, y], on, kind }: Note,
  centre: Vec2,
  find: (target: DimensionTarget) => Vec2 | undefined,
): RenderedNote {
  const at: Vec2 = [centre[0] + x, centre[1] + y];
  const from = (right: number, up: number): Vec2 => [at[0] + right, at[1] + up];
  const isText = kind.type === "text";
  const texts = isText ? kind.text.split("\n") : [`Ra ${kind.ra}`];
  const rows = texts.map((text, row) => ({ at: isText ? from(0, -LETTER - row * ROW_PITCH) : from(6.3, 6), text }));
  const strokes: RenderedNote["strokes"] = isText ? [] : [[at, from(-2.9, 5)], [at, from(6.1, 10.5)]];
  if (kind.type === "surface" && kind.removal === "required") strokes.push([from(-2.9, 5), from(2.9, 5)]);
  const isForbidden = kind.type === "surface" && kind.removal === "not_allowed";
  const circle = isForbidden ? { center: from(0, 3.3), radius: 1.7 } : null;
  return {
    id,
    at,
    text: texts.filter((text) => text.trim()).join(" "),
    rows: rows.filter(({ text }) => text.trim()),
    strokes,
    circle,
    leader: on ? leaderTo(find(on), from(-3, isText ? -LETTER / 2 : 0)) : null,
    problem: on && !find(on) ? GONE : null,
  };
}

const leaderTo = (spot: Vec2 | undefined, start: Vec2): Leader => {
  if (spot) return { line: [start, spot], end: { type: "arrow" } };
  const end: Vec2 = [start[0], start[1] - 10];
  return { line: [start, end], end: { type: "lost", mark_at: [end[0], end[1] - LETTER] } };
};

/** What a view of an assembly shows on the paper. */
export interface OnPaper {
  assembly: Assembly | undefined;
  centre: Vec2;
  top: number;
  middles: Record<InstanceId, Vec2>;
}

/** In one row above the view, apart from those that somebody has put somewhere. */
export function partNumbersOf({ part_numbers }: DrawingView, project: Project, shown: OnPaper): PartNumbers | null {
  if (!part_numbers) return null;
  const { assembly, centre, top, middles } = shown;
  if (!assembly) {
    return { numbers: [], left_out: [], problem: "the view shows a part, and only an assembly has parts to number" };
  }
  const bill = billOf(project, assembly);
  const numbers = bill.flatMap((row): PartNumber[] => {
    const same = assembly.instances.filter((instance) => middles[instance.id] && memberId(instance) === memberId(row));
    const dragged = same.filter(({ id }) => part_numbers[id]);
    return (dragged.length > 0 ? dragged : same.slice(0, 1)).map(({ id }) => {
      const [x, y] = part_numbers[id] ?? [(row.number - (bill.length + 1) / 2) * 11, top + 14.5 - centre[1]];
      const at: Vec2 = [centre[0] + x, centre[1] + y];
      return { number: row.number, instance: id, name: row.name, at, text_height: LETTER, leader: leaderFrom(at, middles[id]!) };
    });
  });
  const left_out = bill.filter(({ number }) => !numbers.some((shown) => shown.number === number)).map(({ name }) => name);
  return { numbers, left_out, problem: null };
}

function leaderFrom(at: Vec2, spot: Vec2): [Vec2, Vec2] | null {
  const way: Vec2 = [spot[0] - at[0], spot[1] - at[1]];
  const length = Math.hypot(...way);
  if (length <= RADIUS) return null;
  return [[at[0] + (way[0] / length) * RADIUS, at[1] + (way[1] / length) * RADIUS], spot];
}

const COLUMNS: [heading: string, width: number][] = [["No.", 15], ["Qty", 15], ["Name", 90], ["Material", 60]];
const ROW_HEIGHT = 5.5;

/** Above the title block of a sheet that is not smaller than A4. */
export function partsListOf({ parts_list, sheet, views }: Drawing, project: Project): RenderedPartsList | null {
  if (!parts_list) return null;
  const model = views.flatMap(({ kind }) => (kind.type === "base" && kind.model.type === "assembly" ? [kind.model] : []))[0];
  if (!model) return { cells: [], left_out: [], problem: "no view shows an assembly" };
  const assembly = project.assemblies.find(({ id }) => id === model.id);
  if (!assembly) return { cells: [], left_out: [], problem: "the assembly was deleted" };
  const lines = billOf(project, assembly).map((row) => {
    const part = "part" in row ? project.parts.find(({ id }) => id === row.part) : undefined;
    return [`${row.number}`, `${row.quantity}`, row.name, part?.material?.name ?? ""];
  });
  const cells = [COLUMNS.map(([heading]) => heading), ...lines].flatMap((texts, row) => {
    let left = sheet.width - 190;
    return texts.map((text, column): SheetCell => {
      const width = COLUMNS[column]![1];
      const at: Vec2 = [left, 46 + row * ROW_HEIGHT];
      left += width;
      return { at, size: [width, ROW_HEIGHT], text, text_height: 2.5 };
    });
  });
  return { cells, left_out: [], problem: null };
}
