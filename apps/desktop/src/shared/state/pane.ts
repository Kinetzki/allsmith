import { createContext, useContext } from "react";

import type { PaneId } from "../model/paneLayout";
import { type Store, useStore } from "./store";

interface PaneHere {
  id: PaneId;
  /** Whether the user works in it. The others are only watched. */
  isActive: boolean;
}

/** The pane that a view stands in. What stands in none, such as the toolbar, belongs to the active one. */
export const PaneContext = createContext<PaneHere | undefined>(undefined);

export const useIsActivePane = (): boolean => useContext(PaneContext)?.isActive ?? true;

/**
 * Like `useStore`, for what there is only once, such as the open tool and the selection. That belongs to the active
 * pane, so a pane that is only watched finds everything `atRest`.
 */
export function useStoreOfActive<T, S>(store: Store<T>, atRest: T, select: (state: T) => S): S {
  const isActive = useIsActivePane();
  return useStore(store, (state) => select(isActive ? state : atRest));
}
