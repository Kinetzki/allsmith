import type { Circuit, Project } from "../../../shared/contract";

/** A circuit has one board at most (A115). */
export const circuitsWithoutBoard = ({ circuits, boards }: Project): Circuit[] =>
  circuits.filter(({ id }) => !boards.some(({ circuit }) => circuit === id));

/** Why there is no new board to be had, for the button that would make one. */
export function whyNoNewBoard(project: Project): string | undefined {
  if (project.circuits.length === 0) return "New board: needs a circuit";
  return circuitsWithoutBoard(project).length === 0 ? "New board: every circuit has one" : undefined;
}
