import { movable } from "../model/handling";
import { itemOf } from "../model/items";
import type { OpenBoard } from "../model/open";

/** The footprints that are selected, by the names that the picture gives them. A pad stands for its footprint. */
export const chosenFootprints = ({ project, board }: OpenBoard, selected: string[]): string[] =>
  movable(project, board, selected).filter((name) => {
    const item = itemOf(project, board, name);
    return item?.type === "loose" || (item?.type === "component" && item.component.footprint !== null);
  });

/** The components among them. A mounting hole and the like is in no circuit, so nothing is wired like it. */
export const chosenComponents = (open: OpenBoard, selected: string[]): string[] =>
  chosenFootprints(open, selected).filter((name) => itemOf(open.project, open.board, name)?.type === "component");

/** Those whose reference or value is to move. Each of these stands for its footprint, too. */
export const namedFootprints = (open: OpenBoard, selected: string[]): string[] =>
  chosenFootprints(
    open,
    selected.map((name) => {
      const item = itemOf(open.project, open.board, name);
      return item?.type === "caption" ? item.owner : name;
    }),
  );
