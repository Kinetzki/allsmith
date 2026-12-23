import type { AssemblyId, DrawingId, FeatureId, FeatureKind, InstanceId, JointId, PartId, Snapshot } from "../contract";
import { clearSelection } from "./selection";
import { session } from "./session";
import { createStore, useStore } from "./store";

export type DocumentRef =
  | { type: "part"; id: PartId }
  | { type: "assembly"; id: AssemblyId }
  | { type: "drawing"; id: DrawingId };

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
}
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
  const { parts, assemblies, drawings } = snapshot.project;
  if (!document || !exists(snapshot, document)) {
    const first = parts[0] ?? assemblies[0] ?? drawings[0];
    const type = parts[0] ? "part" : assemblies[0] ? "assembly" : "drawing";
    if (first || document) openDocument(first ? { type, id: first.id } : null);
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

function exists({ project }: Snapshot, { type, id }: DocumentRef): boolean {
  const documents = { part: project.parts, assembly: project.assemblies, drawing: project.drawings }[type];
  return documents.some((document) => document.id === id);
}

let seen: Snapshot | null = null;
session.subscribe(() => {
  const { snapshot } = session.get();
  if (snapshot === seen) return;
  seen = snapshot;
  reconcileWorkspace(snapshot);
});
