import { useCallback, useContext } from "react";

import type { PaneId } from "../model/paneLayout";
import { PaneContext } from "./pane";
import { onOtherProject, session } from "./session";
import { createStore, useStore } from "./store";
import { documentIn, useActivePane, workspace } from "./workspace";

/** Outside of React, and in the panels, this is about the active pane unless another is named. */
interface DocumentMemory<T> {
  get(document: string, pane?: PaneId): T | undefined;
  useValue(document: string): T | undefined;
  set(document: string, value: T): void;
  /** Like `set`, but for the pane that the component stands in, which the keyboard can reach without activating it. */
  useSet(): (document: string, value: T) => void;
}

interface Kept<T> {
  /** What was set last, in whichever pane. */
  latest: T;
  panes: Record<PaneId, T>;
}

function usePaneHere(): PaneId {
  const active = useActivePane();
  return useContext(PaneContext)?.id ?? active;
}

/**
 * Keeps how each pane looks at each document as long as the project is open. The project itself knows nothing of it. A
 * document that is opened in a pane for the first time looks there as it did last, unless it is not `handedOn` from one
 * pane to the other.
 */
export function createDocumentMemory<T>({ handedOn = true } = {}): DocumentMemory<T> {
  const store = createStore<{ kept: Record<string, Kept<T>> }>({ kept: {} });
  const keep = (document: string, pane: PaneId, value: T, latest = value) => {
    // A view tells where it was left when it goes, which can be because the project was closed.
    if (!session.get().project) return;
    store.set(({ kept }) => ({
      kept: { ...kept, [document]: { latest, panes: { ...kept[document]?.panes, [pane]: value } } },
    }));
  };

  onOtherProject(() => store.set({ kept: {} }));

  let seen = workspace.get();
  workspace.subscribe(() => {
    const before = seen;
    seen = workspace.get();
    const { active, document } = seen;
    const known = handedOn && document && store.get().kept[document.id];
    if (!known || active in known.panes) return;
    const isNewPane = active !== before.active && !(active in before.others);
    if (isNewPane) {
      const value = known.panes[before.active];
      if (value !== undefined) keep(document.id, active, value, known.latest);
    } else if (documentIn(before, active)?.id !== document.id) keep(document.id, active, known.latest);
  });

  return {
    get: (document, pane = workspace.get().active) => store.get().kept[document]?.panes[pane],
    useValue: (document) => {
      const pane = usePaneHere();
      return useStore(store, ({ kept }) => kept[document]?.panes[pane]);
    },
    set: (document, value) => keep(document, workspace.get().active, value),
    useSet: () => {
      const pane = usePaneHere();
      return useCallback((document, value) => keep(document, pane, value), [pane]);
    },
  };
}
