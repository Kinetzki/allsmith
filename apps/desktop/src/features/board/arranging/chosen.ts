import { movable } from "../model/handling";
import { itemOf } from "../model/items";
import type { OpenBoard } from "../model/open";

/** The footprints that are selected, by the names that the picture gives them. A pad stands for its footprint. */
export const chosenFootprints = ({ project, board }: OpenBoard, selected: string[]): string[] =>
  movable(project, board, selected).filter((name) => {
    const item = itemOf(project, board, name);
    return item?.type === "loose" || (item?.type === "component" && item.component.footprint !== null);
  });
