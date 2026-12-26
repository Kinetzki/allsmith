import type { ProblemCounts } from "../contract";
import { backend } from "../ipc/backend";
import { type Failure, toFailure } from "../ipc/failure";
import { oneAtATime } from "./oneAtATime";
import { onChanged, session } from "./session";
import { createStore, useStore } from "./store";

interface CountsState {
  /** For every circuit and board of the open project. */
  counts: ProblemCounts[];
  /** Why the counts may be older than the project. */
  failure: Failure | null;
}

const NOTHING: CountsState = { counts: [], failure: null };

const store = createStore(NOTHING);

const find = ({ counts }: CountsState, id: string) => counts.find(({ item }) => item.id === id);

/** How much is wrong with a circuit or board. Nothing as long as the app has not answered. */
export const problemCountsOf = (id: string): ProblemCounts | undefined => find(store.get(), id);
export const useProblemCounts = (id: string): ProblemCounts | undefined => useStore(store, (state) => find(state, id));
export const useAllProblemCounts = (): ProblemCounts[] => useStore(store, ({ counts }) => counts);
export const useCountsFailure = (): Failure | null => useStore(store, ({ failure }) => failure);

const refresh = oneAtATime(async () => {
  const { epoch } = session.get();
  const isWanted = () => session.get().snapshot !== null && session.get().epoch === epoch;
  try {
    const counts = await backend.query.problemCounts();
    if (isWanted()) store.set({ counts, failure: null });
  } catch (cause) {
    if (isWanted()) store.set({ failure: toFailure(cause) });
  }
});

onChanged((changed) => {
  if (changed.some(({ type }) => type === "circuit" || type === "board")) void refresh();
});

let counted = session.get().epoch;
session.subscribe(() => {
  const { snapshot, epoch } = session.get();
  if (!snapshot) return forget();
  if (epoch === counted) return;
  counted = epoch;
  void refresh();
});

function forget(): void {
  const { counts, failure } = store.get();
  if (counts.length > 0 || failure) store.set(NOTHING);
}
