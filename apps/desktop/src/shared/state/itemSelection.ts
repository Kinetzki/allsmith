import type { Vec2 } from "../geometry/vector";
import { useStoreOfActive } from "./pane";
import { createStore } from "./store";

/** Where something lies on a page or board, in millimetres, and how far it reaches from there. */
export interface Place {
  at: Vec2;
  radius: number;
  /** Whether to come as near as `radius`. Otherwise it is enough that all of the place can be seen. */
  isClose?: boolean;
}

interface ItemSelection {
  /** By the names that the picture gives them. */
  selected: string[];
  /** Where to turn to for something that was not selected in the picture itself. */
  sought: Place | "everything" | null;
  /** The entry of a list that led to this selection, by whatever the list calls it. */
  origin: string | null;
}

const NOTHING: ItemSelection = { selected: [], sought: null, origin: null };

/** What is selected on the page or board in the active pane. */
export const itemSelection = createStore(NOTHING);

export const useItemSelection = <S>(select: (state: ItemSelection) => S): S =>
  useStoreOfActive(itemSelection, NOTHING, select);

export const clearItems = () => itemSelection.set(NOTHING);

/** Selects what is listed elsewhere, and brings it into view. In 3D there is no place to turn to. */
export const showItems = (selected: string[], sought: Place | "everything" | null) =>
  itemSelection.set({ selected, sought, origin: null });

/** Remembers which entry led to the present selection, until something else is selected. */
export const markOrigin = (origin: string) => itemSelection.set({ origin });

/** Follows a click in the picture. A click beside everything has no item. */
export function clickItem(item: string | undefined, extend: boolean): void {
  if (!item) {
    if (!extend) clearItems();
    return;
  }
  const { selected } = itemSelection.get();
  const others = selected.filter((other) => other !== item);
  if (!extend) itemSelection.set({ ...NOTHING, selected: [item] });
  else itemSelection.set({ ...NOTHING, selected: others.length < selected.length ? others : [...selected, item] });
}

/** Drops what is gone, for example after an undo. */
export function keepItems(isThere: (item: string) => boolean): void {
  const { selected } = itemSelection.get();
  const kept = selected.filter(isThere);
  if (kept.length < selected.length) itemSelection.set({ selected: kept, sought: null });
}
