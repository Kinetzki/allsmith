import { useEffect } from "react";

import type { DrawingId, RenderedSheet } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { useSession } from "../../shared/state/session";
import { createStore, useStore } from "../../shared/state/store";

interface SheetState {
  drawing: DrawingId | null;
  sheet: RenderedSheet | undefined;
  failure: Failure | null;
}

const rendered = createStore<SheetState>({ drawing: null, sheet: undefined, failure: null });

/** Renders the drawing whenever the project changes. After a failure the last good sheet stays. */
export function useSheetUpdates(drawing: DrawingId): void {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const epoch = useSession((state) => state.epoch);
  useEffect(() => {
    if (revision === undefined) return;
    if (rendered.get().drawing !== drawing) rendered.set({ drawing, sheet: undefined, failure: null });
    let isCurrent = true;
    backend.query.drawing(drawing).then(
      ({ sheet }) => isCurrent && rendered.set({ sheet, failure: null }),
      (cause: unknown) => isCurrent && rendered.set({ failure: toFailure(cause) }),
    );
    return () => {
      isCurrent = false;
    };
  }, [drawing, revision, epoch]);
}

export const useSheet = (drawing: DrawingId): RenderedSheet | undefined =>
  useStore(rendered, (state) => (state.drawing === drawing ? state.sheet : undefined));

export const useSheetFailure = (): Failure | null => useStore(rendered, (state) => state.failure);
