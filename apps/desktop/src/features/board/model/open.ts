import type { Board, BoardView, Project, SceneRequest } from "../../../shared/contract";

/** The board that is open, with everything it takes to work on it. */
export interface OpenBoard {
  project: Project;
  board: Board;
  /** What the user wants to see of it. */
  view: BoardView;
  /** Distance of the points on which everything new is put, in millimetres. */
  grid: number;
  /** Typed for new tracks. Without it, they are as wide as their net class says. */
  trackWidth: number | null;
}

/** What the app calls it. */
export const requestFor = ({ board, view }: Pick<OpenBoard, "board" | "view">): SceneRequest => ({
  type: "board",
  board: board.id,
  view,
});
