import type { Board, Component, FootprintId, Project } from "../../../shared/contract";
import { compareNames, type ListedComponent } from "../../../shared/flat/listing";
import { reachOf } from "../../../shared/flat/reach";
import type { Vec2 } from "../../../shared/geometry/vector";
import { type Place, showItems } from "../../../shared/state/itemSelection";
import { itemOf } from "./items";
import { componentsOn, footprintOf } from "./lookup";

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
  const item = itemOf(project, board, name);
  if (item?.type === "loose") showItems([name], placeOf(project, item.loose.footprint, item.loose.at));
  if (item?.type === "component") {
    const { component, placement } = item;
    showItems([name], placement ? placeOf(project, component.footprint, placement.at) : "everything");
  }
}

function placeOf(project: Project, footprint: FootprintId | null, at: Vec2): Place {
  const pads = footprintOf(project, footprint)?.pads ?? [];
  return { at, radius: reachOf(pads.map((pad) => pad.at), LEAST_REACH) };
}
