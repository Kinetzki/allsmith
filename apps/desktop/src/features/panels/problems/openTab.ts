import type { CheckedItem } from "../../../shared/contract";
import { session } from "../../../shared/state/session";
import { createStore, useStore } from "../../../shared/state/store";
import { openDocument, workspace } from "../../../shared/state/workspace";

export type Tab = "details" | "problems";

/** One for the whole project, so that whoever goes through problems finds them open in the next document, too. */
const store = createStore<{ tab: Tab }>({ tab: "details" });

let folder = session.get().project?.folder;
session.subscribe(() => {
  const { project } = session.get();
  if (project?.folder === folder) return;
  folder = project?.folder;
  store.set({ tab: "details" });
});

export const useOpenTab = (): Tab => useStore(store, ({ tab }) => tab);

export const openTab = (tab: Tab) => store.set({ tab });

/** Opens a circuit or board with the list of its problems. */
export function openProblems(item: CheckedItem): void {
  if (workspace.get().document?.id !== item.id) openDocument(item);
  openTab("problems");
}
