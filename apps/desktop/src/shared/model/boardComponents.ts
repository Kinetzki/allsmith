import type { Assembly, Board, BoxedComponent, Footprint, InstanceId, Project, ShownModel } from "../contract";
import { assemblyOf, boardOf } from "./lookup";
import { boardAt, instanceIn } from "./members";

/** What stands on a board as people know it: a component of its circuit, or a footprint that belongs to none. */
export interface BoardComponent {
  reference: string;
  value: string;
  /** Missing when the project has lost it. */
  footprint: Footprint | undefined;
}

/** Finds it by the name that pictures give it, as long as it has a place on the board and is assembled. */
export function componentOn(project: Project, board: Board, item: string): BoardComponent | undefined {
  const [type, id] = item.split(":");
  const isMeant = (one: { id: string }) => one.id === id;
  const found =
    type === "loose"
      ? board.loose.find(isMeant)
      : project.circuits.find((circuit) => circuit.id === board.circuit)?.components.find(isMeant);
  const isPlaced = type === "loose" || board.placements.some(({ component }) => component === id);
  if (!found?.fitted || !isPlaced) return undefined;
  const { reference, value, footprint } = found;
  return { reference, value, footprint: project.footprints.find((one) => one.id === footprint) };
}

/** Not everything on a board has a reference. */
export const nameOnBoard = ({ reference, footprint }: Pick<BoardComponent, "reference" | "footprint">): string =>
  reference || (footprint?.name ?? "a component");

/** What a picture or list of an assembly names there, and the board that it is on. */
export function componentIn(
  project: Project,
  assembly: Assembly,
  { instance, item }: { instance: InstanceId; item: string },
): { board: Board; component: BoardComponent } | undefined {
  const board = boardAt(project, instanceIn(assembly, instance));
  const component = board && componentOn(project, board, item);
  return component && { board, component };
}

/** What a box stands in for, in the assembly or on the board that is shown. */
export function componentOf(
  project: Project,
  model: ShownModel,
  { instance, component: { item } }: Pick<BoxedComponent, "instance" | "component">,
): BoardComponent | undefined {
  if (instance === null) {
    const board = boardOf(project, model);
    return board && componentOn(project, board, item);
  }
  const assembly = assemblyOf(project, model);
  return assembly && componentIn(project, assembly, { instance, item })?.component;
}
