import type { ChangedItem, Command, Component, Project } from "../shared/contract";
import { editBoard } from "./boardEdits";
import { editCircuit } from "./circuitEdits";
import { find, without } from "./lists";
import { editFootprint, editSymbol } from "./partEdits";
import { standingOn } from "./standing";

type Of<T extends Command["type"]> = Extract<Command, { type: T }>;

export type ElectronicsCommand = Of<
  | "add_circuit"
  | "rename_circuit"
  | "delete_circuit"
  | "edit_circuit"
  | "add_board"
  | "rename_board"
  | "delete_board"
  | "edit_board"
  | "add_symbol"
  | "edit_symbol"
  | "delete_symbol"
  | "add_footprint"
  | "edit_footprint"
  | "delete_footprint"
  | "add_simulation_model"
  | "rename_simulation_model"
  | "delete_simulation_model"
>;

/** Changes circuits, boards and what they use. Returns everything that looks different afterwards. */
export function changeElectronics(project: Project, command: ElectronicsCommand): ChangedItem[] {
  switch (command.type) {
    case "add_circuit":
      project.circuits.push(command.circuit);
      return [{ type: "circuit", id: command.circuit.id }];
    case "rename_circuit":
      find(project.circuits, command.circuit).name = command.name;
      return [{ type: "circuit", id: command.circuit }];
    case "delete_circuit": {
      find(project.circuits, command.circuit);
      const changed = withBoards(project, command.circuit);
      project.circuits = without(project.circuits, command.circuit);
      project.boards = project.boards.filter(({ circuit }) => circuit !== command.circuit);
      return changed;
    }
    case "edit_circuit": {
      const circuit = find(project.circuits, command.circuit);
      for (const edit of command.edits) editCircuit(project, circuit, edit);
      return withBoards(project, command.circuit);
    }
    case "add_board":
      project.boards.push(command.board);
      return [{ type: "board", id: command.board.id }];
    case "rename_board":
      find(project.boards, command.board).name = command.name;
      return [{ type: "board", id: command.board }];
    case "delete_board":
      project.boards = without(project.boards, command.board);
      return [{ type: "board", id: command.board }];
    case "edit_board": {
      const board = find(project.boards, command.board);
      for (const edit of command.edits) editBoard(project, board, edit);
      return [{ type: "board", id: command.board }];
    }
    case "add_symbol":
      project.symbols.push(command.symbol);
      return [{ type: "symbol", id: command.symbol.id }];
    case "edit_symbol": {
      const isMeant = ({ symbol }: Component) => symbol === command.symbol;
      renumberPins(project, isMeant, editSymbol(find(project.symbols, command.symbol), command.edits));
      const users = project.circuits.filter(({ components }) => components.some(isMeant));
      return [{ type: "symbol", id: command.symbol }, ...users.flatMap(({ id }) => withBoards(project, id))];
    }
    case "delete_symbol":
      project.symbols = without(project.symbols, command.symbol);
      return [{ type: "symbol", id: command.symbol }];
    case "add_footprint":
      project.footprints.push(command.footprint);
      return [{ type: "footprint", id: command.footprint.id }];
    case "edit_footprint":
      editFootprint(find(project.footprints, command.footprint), command.edits);
      return [{ type: "footprint", id: command.footprint }, ...boardsWith(project, command.footprint)];
    case "delete_footprint":
      project.footprints = without(project.footprints, command.footprint);
      return [{ type: "footprint", id: command.footprint }];
    case "add_simulation_model":
      project.simulation_models.push(command.simulation_model);
      return [{ type: "simulation_model", id: command.simulation_model.id }];
    case "rename_simulation_model":
      find(project.simulation_models, command.simulation_model).name = command.name;
      return [{ type: "simulation_model", id: command.simulation_model }];
    case "delete_simulation_model":
      project.simulation_models = without(project.simulation_models, command.simulation_model);
      return [{ type: "simulation_model", id: command.simulation_model }];
  }
}

/** What the components say about their pins goes along with the numbers. */
function renumberPins({ circuits }: Project, isMeant: (component: Component) => boolean, renumbered: Map<string, string>): void {
  for (const component of circuits.flatMap(({ components }) => components).filter(isMeant)) {
    const pins = Object.entries(component.pins).map(([number, use]) => [renumbered.get(number) ?? number, use]);
    component.pins = Object.fromEntries(pins) as Component["pins"];
  }
}

/** Boards show the footprints of their components, so they change along with them. */
export const boardsWith = (project: Project, footprint: string): ChangedItem[] =>
  project.boards
    .filter((board) => standingOn(project, board).some((standing) => standing.footprint?.id === footprint))
    .map(({ id }) => ({ type: "board", id }));

/** A board shows the components of its circuit, so it changes along with it. */
export const withBoards = ({ boards }: Project, circuit: string): ChangedItem[] => [
  { type: "circuit", id: circuit },
  ...boards.filter((board) => board.circuit === circuit).map(({ id }) => ({ type: "board", id }) as const),
];
