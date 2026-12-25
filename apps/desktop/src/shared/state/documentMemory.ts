import { session } from "./session";
import { createStore, useStore } from "./store";

interface DocumentMemory<T> {
  get(document: string): T | undefined;
  useValue(document: string): T | undefined;
  set(document: string, value: T): void;
}

/** Keeps how each document is looked at as long as its project is open. The project itself knows nothing of it. */
export function createDocumentMemory<T>(): DocumentMemory<T> {
  const store = createStore<{ values: Record<string, T> }>({ values: {} });
  session.subscribe(() => {
    if (!session.get().project && Object.keys(store.get().values).length > 0) store.set({ values: {} });
  });
  return {
    get: (document) => store.get().values[document],
    useValue: (document) => useStore(store, ({ values }) => values[document]),
    set: (document, value) => store.set(({ values }) => ({ values: { ...values, [document]: value } })),
  };
}
