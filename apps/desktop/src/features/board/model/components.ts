import type { Board, Component, FootprintId, Project } from "../../../shared/contract";
import { boxAround, boxCorners, grown } from "../../../shared/flat/box";
import { compareNames, type ListedComponent } from "../../../shared/flat/listing";
import { reachOf } from "../../../shared/flat/reach";
import { distance2, middle2, type Vec2 } from "../../../shared/geometry/vector";
import { type Place, showItems } from "../../../shared/state/itemSelection";
import { ownerOf } from "./handling";
import { itemOf } from "./items";
import { componentsOn, footprintOf } from "./lookup";
import type { OpenBoard } from "./open";

/** So much is seen around a small footprint, in millimetres. */
const LEAST_REACH = 5;

/** Everything that belongs on the board, by the name it has in the picture. */
export function listedComponents(project: Project, board: Board): ListedComponent[] {
  const placed = new Set(board.placements.map(({ component }) => component));
  return [
    ...componentsOn(project, board).map(({ id, reference, value, footprint }) => ({
      id: `component:${id}`,
      reference,
      value,
      isWaiting: !placed.has(id),
      lack: footprint === null ? "It has no footprint yet. Choose one in the circuit." : undefined,
    })),
    ...board.loose.map(({ id, reference, value }) => ({ id: `loose:${id}`, reference, value })),
  ];
}

/** Components whose footprints lie beside the board, because nobody has given them a place yet. */
export function unplacedOn(project: Project, board: Board): Component[] {
  const placed = new Set(board.placements.map(({ component }) => component));
  return componentsOn(project, board)
    .filter(({ id, footprint }) => footprint !== null && !placed.has(id))
    .toSorted((a, b) => compareNames(a.reference, b.reference));
}

/** Selects a component and turns to it. One without a place lies somewhere beside the board, so all is shown. */
export function showComponent(project: Project, board: Board, name: string): void {
  if (itemOf(project, board, name)) showItems([name], placeOf(project, board, name) ?? "everything");
}

/** Selects what is still there of these, and comes so close that it fills the view. */
export function showAmong({ project, board }: OpenBoard, names: string[]): void {
  const present = names.filter((name) => itemOf(project, board, name) !== undefined);
  const places = present.map((name) => placeOf(project, board, name)).filter((place) => place !== undefined);
  const box = boxAround(places.flatMap(({ at, radius }) => boxCorners(grown({ min: at, max: at }, radius))));
  if (!box) return showItems(present, "everything");
  const { min, max } = box;
  showItems(present, { at: middle2(min, max), radius: Math.max(max[0] - min[0], max[1] - min[1]) / 2, isClose: true });
}

/**
 * A pad and a name are shown with their footprint. Nothing for what lies beside the board, or is neither a footprint nor
 * laid.
 */
function placeOf(project: Project, board: Board, name: string): Place | undefined {
  const item = itemOf(project, board, ownerOf(project, board, name) ?? name);
  const around = (footprint: FootprintId | null, at: Vec2): Place => {
    const pads = footprintOf(project, footprint)?.pads ?? [];
    return { at, radius: reachOf(pads.map((pad) => pad.at), LEAST_REACH) };
  };
  if (item?.type === "caption") return placeOf(project, board, item.owner);
  if (item?.type === "loose") return around(item.loose.footprint, item.loose.at);
  if (item?.type === "component" && item.placement) return around(item.component.footprint, item.placement.at);
  if (item?.type === "via") return { at: item.via.at, radius: LEAST_REACH };
  if (item?.type === "track") {
    const { from, to } = item.track;
    return { at: middle2(from, to), radius: Math.max(distance2(from, to) / 2, LEAST_REACH) };
  }
  return undefined;
}
