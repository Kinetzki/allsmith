import { useEffect } from "react";

import type { BoardId, BoxedComponent, InstanceId, ShownModel } from "../contract";
import { backend } from "../ipc/backend";
import { type Failure, toFailure } from "../ipc/failure";
import { assemblyOf, boardOf } from "../model/lookup";
import { oneAtATime } from "../state/oneAtATime";
import { onChanged, onShapesLoaded, session, useSession } from "../state/session";
import { createStore, useStore } from "../state/store";

interface BoxesState {
  components: BoxedComponent[];
  /** Why the list may be older than the project. */
  failure: Failure | null;
}

const NOTHING: BoxesState = { components: [], failure: null };

const store = createStore<{ known: Record<string, BoxesState> }>({ known: {} });

/** The models whose boxes are in sight, each with the number of places that show them. */
const watched = new Map<string, { model: ShownModel; places: number }>();

/** What stands as a box in an assembly, or on a board that is shown by itself. */
export function useBoxes({ type, id }: ShownModel): BoxesState {
  const epoch = useSession((state) => state.epoch);
  useEffect(() => watch({ type, id }), [type, id, epoch]);
  return useStore(store, ({ known }) => known[id] ?? NOTHING);
}

/** The box that stands in for a component, if one does. `instance` is the place of its board in an assembly. */
export const useBoxOf = (model: ShownModel, item: string, instance: InstanceId | null): BoxedComponent | undefined =>
  useBoxes(model).components.find((boxed) => boxed.instance === instance && boxed.component.item === item);

function watch(model: ShownModel): () => void {
  const { id } = model;
  const placesNow = () => watched.get(id)?.places ?? 0;
  watched.set(id, { model, places: placesNow() + 1 });
  if (placesNow() === 1) void refresh();
  return () => {
    const places = placesNow() - 1;
    if (places > 0) return void watched.set(id, { model, places });
    watched.delete(id);
    store.set(({ known: { [id]: _, ...known } }) => ({ known }));
  };
}

/** Only on boards is there something that can be a box. */
function boardsIn(model: ShownModel): BoardId[] {
  const project = session.get().snapshot?.project;
  const board = boardOf(project, model);
  if (board) return [board.id];
  const instances = assemblyOf(project, model)?.instances ?? [];
  return instances.flatMap((instance) => ("board" in instance ? [instance.board] : []));
}

const refresh = oneAtATime(async () => {
  await Promise.all([...watched.values()].map(({ model }) => read(model)));
});

async function read(model: ShownModel): Promise<void> {
  const { epoch } = session.get();
  const tell = (change: Partial<BoxesState>) => {
    if (session.get().epoch !== epoch || !watched.has(model.id)) return;
    store.set(({ known }) => ({ known: { ...known, [model.id]: { ...(known[model.id] ?? NOTHING), ...change } } }));
  };
  if (boardsIn(model).length === 0) return tell(NOTHING);
  try {
    tell({ components: await backend.query.boxedComponents(model), failure: null });
  } catch (cause) {
    tell({ failure: toFailure(cause) });
  }
}

onChanged(() => {
  if (watched.size > 0) void refresh();
});
onShapesLoaded((boards) => {
  const isAffected = [...watched.values()].some(({ model }) => boardsIn(model).some((id) => boards.includes(id)));
  if (isAffected) void refresh();
});
