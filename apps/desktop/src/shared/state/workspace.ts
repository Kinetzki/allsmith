import type { FeatureId, FeatureKind, InstanceId, JointId, Project, Snapshot } from "../contract";
import { allItems, itemsOf, type ProjectItem } from "../model/projectItems";
import { clearItems } from "./itemSelection";
import { clearSelection } from "./selection";
import { session } from "./session";
import { createStore, useStore } from "./store";

export type DocumentRef = ProjectItem;

/** What the user is in the middle of. One thing at a time. */
export type Task =
  | { type: "none" }
  | { type: "new_sketch" }
  | { type: "add_feature"; kind: FeatureKind["type"] }
  | { type: "edit_feature"; feature: FeatureId }
  | { type: "sketch"; feature: FeatureId }
  | { type: "insert_part" }
  | { type: "place_instance"; instance: InstanceId }
  | { type: "add_joint" }
  | { type: "edit_joint"; joint: JointId }
  | { type: "interference" }
  | { type: "boxed_components" }
  | { type: "bill_of_materials" };

interface WorkspaceState {
  document: DocumentRef | null;
  task: Task;
}

const IDLE: Task = { type: "none" };

export const workspace = createStore<WorkspaceState>({ document: null, task: IDLE });

const useWorkspace = <S>(select: (state: WorkspaceState) => S): S => useStore(workspace, select);
export const useTask = () => useWorkspace((state) => state.task);
export const useDocument = () => useWorkspace((state) => state.document);

export function openDocument(document: DocumentRef | null): void {
  workspace.set({ document, task: IDLE });
  clearSelection();
  clearItems();
}
/** For answers that can come late: whether the user still looks at this document. */
export const isOpenDocument = (id: string): boolean => workspace.get().document?.id === id;
export const startTask = (task: Task) => workspace.set({ task });
export const endTask = () => workspace.set({ task: IDLE });

/** For answers that can come late: leaves `task` only if the user is still in it. */
export function finishTask(task: Task): void {
  if (workspace.get().task === task) endTask();
}

/** Drops a document or task whose subject is gone, for example after an undo. */
function reconcileWorkspace(snapshot: Snapshot | null): void {
  const { document, task } = workspace.get();
  if (!snapshot) {
    if (document || task !== IDLE) openDocument(null);
    return;
  }
  const { parts, assemblies } = snapshot.project;
  if (!document || !exists(snapshot.project, document)) {
    const first = firstDocument(snapshot.project);
    if (first || document) openDocument(first);
    return;
  }
  if (task.type === "edit_feature" || task.type === "sketch") {
    const part = parts.find(({ id }) => id === document.id);
    if (!part?.features.some(({ id }) => id === task.feature)) endTask();
  }
  const assembly = assemblies.find(({ id }) => id === document.id);
  if (task.type === "edit_joint" && !assembly?.joints.some(({ id }) => id === task.joint)) endTask();
  if (task.type === "place_instance" && !assembly?.instances.some(({ id }) => id === task.instance)) endTask();
}

const exists = (project: Project, { type, id }: DocumentRef): boolean =>
  itemsOf(project, type).some((document) => document.id === id);

/** Symbols and footprints only come along with something else, so they are never opened on their own. */
const firstDocument = (project: Project): DocumentRef | null =>
  allItems(project).find(({ type }) => type !== "symbol" && type !== "footprint") ?? null;

let seen: Snapshot | null = null;
session.subscribe(() => {
  const { snapshot } = session.get();
  if (snapshot === seen) return;
  seen = snapshot;
  reconcileWorkspace(snapshot);
});
