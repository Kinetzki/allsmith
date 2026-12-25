import type { ComponentId } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { unplacedOn } from "../model/components";
import { movable } from "../model/handling";
import { type BoardItem, itemOf } from "../model/items";
import { componentsOn } from "../model/lookup";
import type { OpenBoard } from "../model/open";

/** For which components the user wants a place. */
export interface Wish {
  /** Those that are selected, without the locked ones, or nothing for all that have no place yet. */
  components: ComponentId[] | null;
  /** How many these are, with the locked ones. */
  amount: number;
  /** References of those that stay where they are. */
  locked: string[];
  /** What this is called where there is room for a sentence. */
  title: string;
}

export function forUnplaced({ project, board }: OpenBoard): Wish {
  const amount = unplacedOn(project, board).length;
  const all = componentsOn(project, board).every(({ footprint }) => footprint !== null) ? "" : " with a footprint";
  const title =
    amount === 0
      ? `Every component${all} has a place. Select those that are to get a new one.`
      : `Suggest places for ${amount === 1 ? "the one component" : `the ${amount} components`} without one`;
  return { components: null, amount, locked: [], title };
}

/** For the selected components, also when they have a place already, and without any for all that have none. */
export function wishFor(open: OpenBoard, selected: string[]): Wish {
  const { project, board } = open;
  const chosen = movable(project, board, selected).flatMap((name) => {
    const item = itemOf(project, board, name);
    return item?.type === "component" && item.component.footprint !== null ? item : [];
  });
  const [first] = chosen;
  if (!first) return forUnplaced(open);
  return {
    components: chosen.filter((item) => !isLocked(item)).map(({ component }) => component.id),
    amount: chosen.length,
    locked: chosen.filter(isLocked).map(({ component }) => component.reference).toSorted(compareNames),
    title:
      chosen.length === 1
        ? `Suggest a place for ${first.component.reference}`
        : `Suggest places for the ${chosen.length} selected`,
  };
}

const isLocked = ({ placement }: Extract<BoardItem, { type: "component" }>): boolean => placement?.locked === true;
