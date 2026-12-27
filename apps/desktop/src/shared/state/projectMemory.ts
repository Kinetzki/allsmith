import { session } from "./session";
import { createStore, useStore } from "./store";

interface ProjectMemory<T> {
  useValue(key: string): T | undefined;
  set(key: string, value: T): void;
  forget(key: string): void;
}

/** Keeps something for each key, as long as the project is open. The project itself knows nothing of it. */
export function createProjectMemory<T>(): ProjectMemory<T> {
  const store = createStore<{ kept: Record<string, T> }>({ kept: {} });
  session.subscribe(() => {
    if (!session.get().project && Object.keys(store.get().kept).length > 0) store.set({ kept: {} });
  });
  return {
    useValue: (key) => useStore(store, ({ kept }) => kept[key]),
    set: (key, value) => store.set(({ kept }) => ({ kept: { ...kept, [key]: value } })),
    forget: (key) => {
      const { [key]: known, ...others } = store.get().kept;
      if (known !== undefined) store.set({ kept: others });
    },
  };
}
