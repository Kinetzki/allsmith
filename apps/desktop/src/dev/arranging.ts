import { unplacedOn } from "../features/board/model/components";
import { componentsOn } from "../features/board/model/lookup";
import type { Board, ComponentId, Placement, Point, Project } from "../shared/contract";
import { pointsOf } from "../shared/flat/shapes";
import { distance2 } from "../shared/geometry/vector";
import { refusal } from "./refusal";

/** From one place to the next, and from the edge of the board to the first. */
const STEP = 5;

interface Suggestion {
  placements: Placement[];
  /** References of those for which there is no room. */
  without_room: string[];
}

/**
 * Fills the board with components from the lower left on, whatever they are connected with. Takes all without a place
 * when none are chosen. Locked ones stay, as in the app.
 */
export function suggestPlaces(project: Project, board: Board, chosen: ComponentId[] | null): Suggestion {
  const components = componentsOn(project, board).filter(({ footprint }) => footprint !== null);
  const unknown = chosen?.find((id) => !components.some((component) => component.id === id));
  if (unknown) throw refusal("NOT_FOUND", `there is no component \`${unknown}\``);
  const placementOf = (id: ComponentId) => board.placements.find(({ component }) => component === id);
  const moving = (chosen ? components.filter(({ id }) => chosen.includes(id)) : unplacedOn(project, board)).filter(
    ({ id }) => !placementOf(id)?.locked,
  );
  const staying = board.placements.filter(({ component }) => !moving.some(({ id }) => id === component));
  const free = placesOn(board).filter((place) => staying.every(({ at }) => distance2(at, place) >= STEP));
  return {
    placements: moving.slice(0, free.length).map(({ id }, index) => ({
      side: "front",
      locked: false,
      reference_text: null,
      value_text: null,
      ...placementOf(id),
      component: id,
      at: free[index] ?? [0, 0],
      angle: 0,
    })),
    without_room: moving.slice(free.length).map(({ reference }) => reference),
  };
}

function placesOn({ outline }: Board): Point[] {
  const corners = outline.type === "own" ? outline.shapes.flatMap(pointsOf) : [];
  const [right, top] = ([0, 1] as const).map((axis) => Math.max(0, ...corners.map((corner) => corner[axis])));
  const along = (end = 0) => Array.from({ length: Math.max(0, Math.ceil(end / STEP) - 1) }, (_, index) => STEP * (index + 1));
  return along(top).flatMap((y) => along(right).map((x): Point => [x, y]));
}
