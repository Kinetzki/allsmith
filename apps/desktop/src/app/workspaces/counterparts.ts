import { showComponent, showNet, turnFlat } from "../../features/board";
import { turnToComponent, turnToNet } from "../../features/circuit";
import type { Board, Circuit, Project } from "../../shared/contract";
import type { Counterpart } from "../../shared/flat/Counterpart";
import { nearestOf, turnToDocument } from "../../shared/state/workspace";

/** Opens a board from above, where `item` is selected. */
export function showOnBoard(project: Project, board: Board, item: string): void {
  openFlat(board);
  showComponent(project, board, item);
}

/** Leads from a circuit to its board. With several, that is the one that is nearest to the user. */
export function boardFor(project: Project, circuit: Circuit): Counterpart | undefined {
  const boards = project.boards.filter((board) => board.circuit === circuit.id);
  if (boards.length === 0) return undefined;
  const isMissing = (id: string) => circuit.components.find((one) => one.id === id)?.presence.on_board !== true;
  return {
    label: "Show on the board",
    icon: "board",
    wayTo: (sought) => {
      if ("component" in sought && isMissing(sought.component)) return undefined;
      return () => {
        const board = nearestOf("board", boards);
        if (!board) return;
        if ("component" in sought) return showOnBoard(project, board, `component:${sought.component}`);
        openFlat(board);
        showNet(sought.net, "everything");
      };
    },
  };
}

/** Leads from a board to its circuit. */
export function circuitFor(project: Project, board: Board): Counterpart | undefined {
  const circuit = project.circuits.find(({ id }) => id === board.circuit);
  if (!circuit) return undefined;
  const isDrawn = (id: string) => circuit.components.some((one) => one.id === id && one.units.length > 0);
  return {
    label: "Show in the circuit",
    icon: "circuit",
    wayTo: (sought) => {
      if ("component" in sought && !isDrawn(sought.component)) return undefined;
      return () => {
        turnToDocument({ type: "circuit", id: circuit.id });
        if ("component" in sought) turnToComponent(project, circuit, sought.component);
        else void turnToNet(project, circuit, sought.net);
      };
    },
  };
}

function openFlat({ id }: Board): void {
  turnToDocument({ type: "board", id });
  turnFlat(id);
}
