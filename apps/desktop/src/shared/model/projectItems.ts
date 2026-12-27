import type { ChangedItem, Project } from "../contract";

/** Anything in a project that has a name of its own. */
export type ProjectItem = Exclude<ChangedItem, { type: "project" }>;
export type ItemType = ProjectItem["type"];
/** What the window is set up for. The others belong to the circuits and boards that use them. */
export type Mode = Exclude<ItemType, "symbol" | "footprint" | "simulation_model">;

const LISTS = {
  part: "parts",
  assembly: "assemblies",
  drawing: "drawings",
  circuit: "circuits",
  board: "boards",
  symbol: "symbols",
  footprint: "footprints",
  simulation_model: "simulation_models",
} as const satisfies Record<ItemType, keyof Project>;

/** In the order in which a project lists them. */
export const ITEM_TYPES = Object.keys(LISTS) as ItemType[];

export const modeOf = (type: ItemType): Mode => {
  if (type === "symbol" || type === "simulation_model") return "circuit";
  return type === "footprint" ? "board" : type;
};

export const MODES = ITEM_TYPES.filter((type): type is Mode => modeOf(type) === type);

export const itemsOf = (project: Project, type: ItemType): { id: string; name: string }[] => project[LISTS[type]];

export const allItems = (project: Project): ProjectItem[] =>
  ITEM_TYPES.flatMap((type) => itemsOf(project, type).map(({ id }) => ({ type, id })));
