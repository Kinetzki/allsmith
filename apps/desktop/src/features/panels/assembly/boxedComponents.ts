import type { Assembly, AssemblyId, BoxedComponent } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { type Failure, toFailure } from "../../../shared/ipc/failure";
import { oneAtATime } from "../../../shared/state/oneAtATime";
import type { PickedComponent } from "../../../shared/state/selection";
import { onChanged, onShapesLoaded, session } from "../../../shared/state/session";
import { createStore, useStore } from "../../../shared/state/store";
import { shownDocuments, workspace } from "../../../shared/state/workspace";

interface BoxesState {
  components: BoxedComponent[];
  /** Why the list may be older than the project. */
  failure: Failure | null;
}

const NOTHING: BoxesState = { components: [], failure: null };

/** Of every assembly that is open in a pane. */
const store = createStore<{ known: Record<AssemblyId, BoxesState> }>({ known: {} });

/** What stands as a box in an assembly. */
export const useBoxes = (assembly: AssemblyId): BoxesState => useStore(store, ({ known }) => known[assembly] ?? NOTHING);

/** The box that stands in for a component, if one does. */
export const useBoxOf = ({ instance, item }: PickedComponent): BoxedComponent | undefined =>
  useStore(store, ({ known }) =>
    Object.values(known)
      .flatMap(({ components }) => components)
      .find((boxed) => boxed.instance === instance && boxed.component.item === item),
  );

/** Only boards have something that can be a box. */
function openAssemblies(): Assembly[] {
  const shown = shownDocuments().map(({ id }) => id);
  const assemblies = session.get().snapshot?.project.assemblies ?? [];
  return assemblies.filter(({ id, instances }) => shown.includes(id) && instances.some((instance) => "board" in instance));
}

const refresh = oneAtATime(async () => {
  await Promise.all(openAssemblies().map(({ id }) => read(id)));
});

async function read(id: AssemblyId): Promise<void> {
  const { epoch } = session.get();
  const tell = (change: Partial<BoxesState>) => {
    if (session.get().epoch !== epoch || !openAssemblies().some((assembly) => assembly.id === id)) return;
    store.set(({ known }) => ({ known: { ...known, [id]: { ...(known[id] ?? NOTHING), ...change } } }));
  };
  try {
    tell({ components: await backend.query.boxedComponents(id), failure: null });
  } catch (cause) {
    tell({ failure: toFailure(cause) });
  }
}

let listed: { ids: AssemblyId[]; epoch: number } = { ids: [], epoch: session.get().epoch };

function follow(): void {
  const { epoch } = session.get();
  const ids = openAssemblies().map(({ id }) => id);
  const kept = epoch === listed.epoch ? listed.ids.filter((id) => ids.includes(id)) : [];
  if (kept.length === listed.ids.length && kept.length === ids.length) {
    listed.epoch = epoch;
    return;
  }
  listed = { ids, epoch };
  store.set(({ known }) => ({ known: Object.fromEntries(Object.entries(known).filter(([id]) => kept.includes(id))) }));
  if (kept.length < ids.length) void refresh();
}

workspace.subscribe(follow);
session.subscribe(follow);

onChanged(() => {
  if (openAssemblies().length > 0) void refresh();
});
onShapesLoaded((boards) => {
  const isAffected = openAssemblies().some(({ instances }) =>
    instances.some((instance) => "board" in instance && boards.includes(instance.board)),
  );
  if (isAffected) void refresh();
});
