import type {
  Command,
  Drawing,
  DrawingView,
  Note,
  NoteId,
  RenderedSheet,
  ViewId,
  ViewKind,
} from "../../../shared/contract";
import { distance2, nearestOnLine, type Vec2 } from "../../../shared/geometry/vector";
import type { DrawingTool, SheetItem } from "../editor";
import { newId } from "../../../shared/model/ids";
import { axesOf, onPaper, originOf, positionOf } from "./axes";
import { dimensionFor } from "./dimensions";
import type { ViewEdge } from "./edges";
import { kindOf, noteOf, notesOn, numberOn } from "./notes";
import { freeViewName, keepInLine, movedTo, sectionName, sideOf } from "./placing";
import { sectionKind } from "./sections";
import { explodedTo, linesOf, VIEW_NAMES, withLines } from "./views";

type NewView = Extract<Command, { type: "add_view" }>;

const seenFrom = (centre: Vec2, at: Vec2): Vec2 => [at[0] - centre[0], at[1] - centre[1]];

/** A view that comes from another one shows the same kinds of lines. */
function addView(drawing: Drawing, name: string, kind: ViewKind, position: Vec2, parent?: ViewId): NewView {
  const view: DrawingView = { id: newId(), name, position, kind };
  const from = drawing.views.find(({ id }) => id === parent);
  const lines = from ? linesOf(from) : { hidden: kind.type !== "base" || kind.direction !== "isometric", smooth: false };
  return { type: "add_view", drawing: drawing.id, view: withLines(view, lines) };
}

/** The view that the current tool puts at a point on the sheet. Undefined while something is missing. */
export function viewAt(
  drawing: Drawing,
  sheet: RenderedSheet | undefined,
  tool: DrawingTool,
  at: Vec2,
): NewView | undefined {
  if (tool.type === "base_view") {
    const { model, direction, exploded } = tool;
    if (!model) return undefined;
    const kind = explodedTo({ type: "base", model, direction }, exploded);
    return addView(drawing, freeViewName(drawing, VIEW_NAMES[direction]), kind, at);
  }
  if (tool.type === "projected_view") {
    const parent = drawing.views.find(({ id }) => id === tool.parent);
    const beside = positionOf(sheet, tool.parent);
    if (!parent || !beside) return undefined;
    const side = sideOf(beside, at);
    const kind: ViewKind = { type: "projected", parent: parent.id, side };
    const name = freeViewName(drawing, `${parent.name}, ${side}`);
    return addView(drawing, name, kind, keepInLine(side, beside, at), parent.id);
  }
  if (tool.type === "section_view") {
    const { at: position } = tool.cut;
    const axes = axesOf(sheet, tool.parent);
    if (position === undefined || !axes) return undefined;
    const kind = sectionKind(tool.parent, axes, { ...tool.cut, at: position });
    return addView(drawing, sectionName(drawing), kind, at, tool.parent);
  }
  return undefined;
}

/** The dimension for the picked edges with its text at a point on the sheet. */
export function dimensionAt(
  drawing: Drawing,
  sheet: RenderedSheet,
  tool: Extract<DrawingTool, { type: "dimension" }>,
  at: Vec2,
): Extract<Command, { type: "add_dimension" }> | undefined {
  const kind = dimensionFor(tool.picks, tool.round);
  const view = sheet.views.find(({ id }) => id === tool.view);
  if (!kind || !view) return undefined;
  const text_at = seenFrom(view.position, at);
  return { type: "add_dimension", drawing: drawing.id, dimension: { id: newId(), view: view.id, kind, text_at } };
}

/** The nearest point of a line that is not further away than `reach`. */
function snapTo(line: Vec2[], at: Vec2, reach: number): Vec2 {
  let [nearest, least] = [at, reach];
  for (const [index, to] of line.slice(1).entries()) {
    const place = nearestOnLine(at, line[index]!, to);
    const distance = distance2(at, place);
    if (distance <= least) [nearest, least] = [place, distance];
  }
  return nearest;
}

/**
 * What was typed for the current tool at a point on the sheet. Undefined while something is missing. Within `reach` of
 * its edge, a mark stands right on it.
 */
export function noteAt(
  drawing: Drawing,
  sheet: RenderedSheet,
  { draft, view, picks: [edge] }: Extract<DrawingTool, { type: "note" }>,
  at: Vec2,
  reach = 0,
): Extract<Command, { type: "add_note" }> | undefined {
  const kind = kindOf(draft);
  if (!kind) return undefined;
  const add = (note: Omit<Note, "id" | "kind">) =>
    ({ type: "add_note", drawing: drawing.id, note: { id: newId(), kind, ...note } }) as const;
  if (!view || !edge) return add({ at });
  const [centre, origin] = [positionOf(sheet, view), originOf(sheet, view)];
  if (!centre || !origin) return undefined;
  const isMark = kind.type === "surface";
  const place = isMark ? snapTo(onPaper(edge.points, origin, sheet.sheet.scale), at, reach) : at;
  return add({ view, on: edge.target, at: seenFrom(centre, place) });
}

/** Points a note to an edge. The note stays where it is on the paper. */
export function pointTo(
  drawing: Drawing,
  sheet: RenderedSheet,
  id: NoteId,
  view: ViewId,
  { target }: ViewEdge,
): Extract<Command, { type: "edit_note" }> | undefined {
  const note = noteOf(drawing, id);
  const shown = notesOn(sheet).find((shown) => shown.id === id);
  const centre = positionOf(sheet, view);
  return note && shown && centre && editNote(drawing, { ...note, view, on: target, at: seenFrom(centre, shown.at) });
}

/** How far an item really moves when it is dragged by some distance. */
export function allowedShift(drawing: Drawing, sheet: RenderedSheet, item: SheetItem, by: Vec2): Vec2 {
  const view = item.type === "view" && drawing.views.find(({ id }) => id === item.id);
  const from = view && positionOf(sheet, view.id);
  if (!from) return by;
  const [x, y] = movedTo(sheet, view, [from[0] + by[0], from[1] + by[1]]);
  return [x - from[0], y - from[1]];
}

/** Undefined for a drag that ends where it began, so that it takes no undo step. */
export function moveItem(drawing: Drawing, sheet: RenderedSheet, item: SheetItem, by: Vec2): Command | undefined {
  const [x, y] = allowedShift(drawing, sheet, item, by);
  if (x === 0 && y === 0) return undefined;
  const shifted = (at: Vec2): Vec2 => [at[0] + x, at[1] + y];
  switch (item.type) {
    case "view": {
      const view = drawing.views.find(({ id }) => id === item.id);
      const from = positionOf(sheet, item.id);
      return view && from && editView(drawing, { ...view, position: shifted(from) });
    }
    case "dimension": {
      const dimension = drawing.dimensions.find(({ id }) => id === item.id);
      return (
        dimension && {
          type: "edit_dimension",
          drawing: drawing.id,
          dimension: { ...dimension, text_at: shifted(dimension.text_at) },
        }
      );
    }
    case "note": {
      const note = noteOf(drawing, item.id);
      // A mark near its line stands on it, which is not quite the place that is saved.
      const shown = notesOn(sheet).find(({ id }) => id === item.id);
      const centre: Vec2 | undefined = note?.view ? positionOf(sheet, note.view) : [0, 0];
      return note && shown && centre && editNote(drawing, { ...note, at: seenFrom(centre, shifted(shown.at)) });
    }
    case "part_number": {
      const view = drawing.views.find(({ id }) => id === item.view);
      const shown = numberOn(sheet, item.view, item.id);
      const centre = positionOf(sheet, item.view);
      if (!view || !shown || !centre) return undefined;
      const place = seenFrom(centre, shifted(shown.at));
      return editView(drawing, { ...view, part_numbers: { ...view.part_numbers, [item.id]: place } });
    }
  }
}

export const editView = (drawing: Drawing, view: DrawingView): Command => ({ type: "edit_view", drawing: drawing.id, view });

export const editNote = (drawing: Drawing, note: Note) => ({ type: "edit_note", drawing: drawing.id, note }) as const;

/** Undefined for a part number. All numbers of a view come and go together. */
export function deleteItem(drawing: Drawing, { type, id }: SheetItem): Command | undefined {
  switch (type) {
    case "view":
      return { type: "delete_view", drawing: drawing.id, view: id };
    case "dimension":
      return { type: "delete_dimension", drawing: drawing.id, dimension: id };
    case "note":
      return { type: "delete_note", drawing: drawing.id, note: id };
    case "part_number":
      return undefined;
  }
}
