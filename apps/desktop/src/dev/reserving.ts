import type { BoardId, Project } from "../shared/contract";
import { refusal } from "./refusal";

/** Refuses a change of the board that the router works on, and of what makes it up: its circuit and its outline. */
export function refuseReserved(before: Project, after: Project, board: BoardId | null): void {
  if (board === null || JSON.stringify(makingUp(before, board)) === JSON.stringify(makingUp(after, board))) return;
  const name = before.boards.find(({ id }) => id === board)?.name;
  const message = `the router is working on ${name}, so neither the board nor its schematic can change`;
  throw refusal("BOARD_BUSY", message, { board });
}

function makingUp({ parts, circuits, boards }: Project, id: BoardId): unknown[] {
  const board = boards.find((one) => one.id === id);
  const outline = board?.outline;
  const sketch =
    outline?.type === "sketch"
      ? parts.find((part) => part.id === outline.part)?.features.find((step) => step.id === outline.sketch)
      : undefined;
  return [board, circuits.find((circuit) => circuit.id === board?.circuit), sketch];
}
