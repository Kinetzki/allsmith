import { useContext } from "react";

import type { PaneId } from "../model/paneLayout";
import { PaneContext } from "./pane";
import { session } from "./session";
import { createStore, useStore } from "./store";
import { documentIn, useActivePane, workspace } from "./workspace";

/** Outside of React, and in the panels, this is about the active pane. */
interface DocumentMemory<T> {
  get(document: string): T | undefined;
  useValue(document: string): T | undefined;
  set(document: string, value: T): void;
}

interface Kept<T> {
  /** What was set last, in whichever pane. */
  latest: T;
  panes: Record<PaneId, T>;
}

/**
 * Keeps how each pane looks at each document as long as the project is open. The project itself knows nothing of it. A
 * document that is opened in a pane for the first time looks there as it did last.
 */
export function createDocumentMemory<T>(): DocumentMemory<T> {
  const store = createStore<{ kept: Record<string, Kept<T>> }>({ kept: {} });
  const keep = (document: string, pane: PaneId, value: T, latest = value) =>
    store.set(({ kept }) => ({
      kept: { ...kept, [document]: { latest, panes: { ...kept[document]?.panes, [pane]: value } } },
    }));

  session.subscribe(() => {
    if (!session.get().project && Object.keys(store.get().kept).length > 0) store.set({ kept: {} });
  });

  let seen = workspace.get();
  workspace.subscribe(() => {
    const before = seen;
    seen = workspace.get();
    const { active, document } = seen;
    const known = document && store.get().kept[document.id];
    if (!known || active in known.panes) return;
    const isNewPane = active !== before.active && !(active in before.others);
    if (isNewPane) {
      const value = known.panes[before.active];
      if (value !== undefined) keep(document.id, active, value, known.latest);
    } else if (documentIn(before, active)?.id !== document.id) keep(document.id, active, known.latest);
  });

  return {
    get: (document) => store.get().kept[document]?.panes[workspace.get().active],
    useValue: (document) => {
      const active = useActivePane();
      const pane = useContext(PaneContext)?.id ?? active;
      return useStore(store, ({ kept }) => kept[document]?.panes[pane]);
    },
    set: (document, value) => keep(document, workspace.get().active, value),
  };
}
