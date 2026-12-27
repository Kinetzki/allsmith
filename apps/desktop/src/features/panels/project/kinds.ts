import type { Command } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { emptyPage } from "../../../shared/model/emptyPage";
import type { ItemType } from "../../../shared/model/projectItems";

export interface Creation {
  /** New ones are called by it and a number. */
  noun: string;
  command(id: string, name: string): Command;
}

interface ItemKind {
  title: string;
  icon: IconName;
  /** Missing when the user cannot make one here, or is asked more than a name before. */
  create?: Creation;
  rename?(id: string, name: string): Command;
  remove(id: string): Command;
}

/** How each kind of item is listed in the project, and what can be done with it there. */
export const KINDS: Record<ItemType, ItemKind> = {
  part: {
    title: "Parts",
    icon: "part",
    create: { noun: "Part", command: (id, name) => ({ type: "add_part", id, name }) },
    rename: (part, name) => ({ type: "rename_part", part, name }),
    remove: (part) => ({ type: "delete_part", part }),
  },
  assembly: {
    title: "Assemblies",
    icon: "assembly",
    create: { noun: "Assembly", command: (id, name) => ({ type: "add_assembly", id, name }) },
    rename: (assembly, name) => ({ type: "rename_assembly", assembly, name }),
    remove: (assembly) => ({ type: "delete_assembly", assembly }),
  },
  drawing: {
    title: "Drawings",
    icon: "drawing",
    create: {
      noun: "Drawing",
      command: (id, name) => ({
        type: "add_drawing",
        id,
        name,
        sheet: { width: 420, height: 297, scale: 1, projection: "first" },
      }),
    },
    rename: (drawing, name) => ({ type: "rename_drawing", drawing, name }),
    remove: (drawing) => ({ type: "delete_drawing", drawing }),
  },
  circuit: {
    title: "Circuits",
    icon: "circuit",
    create: {
      noun: "Circuit",
      command: (id, name) => ({
        type: "add_circuit",
        circuit: { id, name, pages: [emptyPage("Page 1")], components: [], accepted: [], test_setups: [] },
      }),
    },
    rename: (circuit, name) => ({ type: "rename_circuit", circuit, name }),
    remove: (circuit) => ({ type: "delete_circuit", circuit }),
  },
  board: {
    title: "Boards",
    icon: "board",
    rename: (board, name) => ({ type: "rename_board", board, name }),
    remove: (board) => ({ type: "delete_board", board }),
  },
  symbol: {
    title: "Symbols",
    icon: "symbol",
    remove: (symbol) => ({ type: "delete_symbol", symbol }),
  },
  footprint: {
    title: "Footprints",
    icon: "footprint",
    remove: (footprint) => ({ type: "delete_footprint", footprint }),
  },
  simulation_model: {
    title: "Simulation models",
    icon: "simulation_model",
    rename: (simulation_model, name) => ({ type: "rename_simulation_model", simulation_model, name }),
    remove: (simulation_model) => ({ type: "delete_simulation_model", simulation_model }),
  },
};
