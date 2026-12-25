import type { ChangedItem, Project } from "../contract";

/** Anything in a project that has a name of its own. */
export type ProjectItem = Exclude<ChangedItem, { type: "project" }>;
export type ItemType = ProjectItem["type"];

const LISTS = {
  part: "parts",
  assembly: "assemblies",
  drawing: "drawings",
  circuit: "circuits",
  board: "boards",
  symbol: "symbols",
  footprint: "footprints",
} as const satisfies Record<ItemType, keyof Project>;

/** In the order in which a project lists them. */
export const ITEM_TYPES = Object.keys(LISTS) as ItemType[];

export const itemsOf = (project: Project, type: ItemType): { id: string; name: string }[] => project[LISTS[type]];

export const allItems = (project: Project): ProjectItem[] =>
  ITEM_TYPES.flatMap((type) => itemsOf(project, type).map(({ id }) => ({ type, id })));
