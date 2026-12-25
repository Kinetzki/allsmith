import type { Assembly, BoardId, BoxedComponent } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { type Failure, toFailure } from "../../../shared/ipc/failure";
import { oneAtATime } from "../../../shared/state/oneAtATime";
import type { PickedComponent } from "../../../shared/state/selection";
import { onChanged, onShapesLoaded, session } from "../../../shared/state/session";
import { createStore, useStore } from "../../../shared/state/store";
import { workspace } from "../../../shared/state/workspace";

interface BoxesState {
  components: BoxedComponent[];
  /** Why the list may be older than the project. */
  failure: Failure | null;
}

const NOTHING: BoxesState = { components: [], failure: null };

const store = createStore(NOTHING);

/** What stands as a box in the open assembly. */
export const useBoxes = (): BoxesState => useStore(store, (state) => state);

/** The box that stands in for a component, if one does. */
export const useBoxOf = ({ instance, item }: PickedComponent): BoxedComponent | undefined =>
  useStore(store, ({ components }) =>
    components.find((boxed) => boxed.instance === instance && boxed.component.item === item),
  );

/** Only boards have something that can be a box. */
function openAssembly(): Assembly | undefined {
  const { document } = workspace.get();
  const assembly = session.get().snapshot?.project.assemblies.find(({ id }) => id === document?.id);
  return assembly?.instances.some((instance) => "board" in instance) ? assembly : undefined;
}

const refresh = oneAtATime(async () => {
  const id = openAssembly()?.id;
  if (id === undefined) return;
  const { epoch } = session.get();
  const isWanted = () => openAssembly()?.id === id && session.get().epoch === epoch;
  try {
    const components = await backend.query.boxedComponents(id);
    if (isWanted()) store.set({ components, failure: null });
  } catch (cause) {
    if (isWanted()) store.set({ failure: toFailure(cause) });
  }
});

let listed: { id: string | undefined; epoch: number } = { id: undefined, epoch: session.get().epoch };

function follow(): void {
  const next = { id: openAssembly()?.id, epoch: session.get().epoch };
  if (next.id === listed.id && next.epoch === listed.epoch) return;
  listed = next;
  store.set(NOTHING);
  if (next.id !== undefined) void refresh();
}

workspace.subscribe(follow);
session.subscribe(follow);

const has = (assembly: Assembly | undefined, boards: BoardId[]) =>
  assembly?.instances.some((instance) => "board" in instance && boards.includes(instance.board));

onChanged(() => {
  if (openAssembly()) void refresh();
});
onShapesLoaded((boards) => {
  if (has(openAssembly(), boards)) void refresh();
});
