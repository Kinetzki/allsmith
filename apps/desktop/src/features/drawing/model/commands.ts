import type { Command, Drawing, DrawingView, RenderedSheet, ViewId, ViewKind } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { DrawingTool, SheetItem } from "../editor";
import { newId } from "../../../shared/model/ids";
import { axesOf, positionOf } from "./axes";
import { dimensionFor } from "./dimensions";
import { freeViewName, keepInLine, movedTo, sectionName, sideOf } from "./placing";
import { sectionKind } from "./sections";
import { explodedTo, linesOf, VIEW_NAMES, withLines } from "./views";

type NewView = Extract<Command, { type: "add_view" }>;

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
  const text_at: Vec2 = [at[0] - view.position[0], at[1] - view.position[1]];
  return { type: "add_dimension", drawing: drawing.id, dimension: { id: newId(), view: view.id, kind, text_at } };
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
  if (item.type === "view") {
    const view = drawing.views.find(({ id }) => id === item.id);
    const from = positionOf(sheet, item.id);
    return view && from && editView(drawing, { ...view, position: shifted(from) });
  }
  const dimension = drawing.dimensions.find(({ id }) => id === item.id);
  return (
    dimension && {
      type: "edit_dimension",
      drawing: drawing.id,
      dimension: { ...dimension, text_at: shifted(dimension.text_at) },
    }
  );
}

export const editView = (drawing: Drawing, view: DrawingView): Command => ({ type: "edit_view", drawing: drawing.id, view });

export const deleteItem = (drawing: Drawing, { type, id }: SheetItem): Command =>
  type === "view"
    ? { type: "delete_view", drawing: drawing.id, view: id }
    : { type: "delete_dimension", drawing: drawing.id, dimension: id };
