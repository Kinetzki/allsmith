import { useEffect } from "react";

import type { DrawingId, RenderedSheet } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { useSession } from "../../shared/state/session";
import { createStore, useStore } from "../../shared/state/store";
import { shownDocuments } from "../../shared/state/workspace";

interface SheetState {
  sheet?: RenderedSheet;
  failure: Failure | null;
}

const rendered = createStore<{ sheets: Record<DrawingId, SheetState> }>({ sheets: {} });

/** A sheet can be large, so only those that can be seen are kept. */
function keep(drawing: DrawingId, change: SheetState): void {
  const seen = new Set([drawing, ...shownDocuments().map(({ id }) => id)]);
  rendered.set(({ sheets }) => ({
    sheets: {
      ...Object.fromEntries(Object.entries(sheets).filter(([id]) => seen.has(id))),
      [drawing]: { ...sheets[drawing], ...change },
    },
  }));
}

/** Renders the drawing whenever the project changes. After a failure the last good sheet stays. */
export function useSheetUpdates(drawing: DrawingId): void {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const epoch = useSession((state) => state.epoch);
  useEffect(() => {
    if (revision === undefined) return;
    let isCurrent = true;
    backend.query.drawing(drawing).then(
      ({ sheet }) => isCurrent && keep(drawing, { sheet, failure: null }),
      (cause: unknown) => isCurrent && keep(drawing, { failure: toFailure(cause) }),
    );
    return () => {
      isCurrent = false;
    };
  }, [drawing, revision, epoch]);
}

export const useSheet = (drawing: DrawingId): RenderedSheet | undefined =>
  useStore(rendered, ({ sheets }) => sheets[drawing]?.sheet);

export const useSheetFailure = (drawing: DrawingId): Failure | null =>
  useStore(rendered, ({ sheets }) => sheets[drawing]?.failure ?? null);
