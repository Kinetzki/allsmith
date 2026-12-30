import type { FeatureId, FeatureKind, InstanceId, JointId, Project, Snapshot } from "../contract";
import {
  type Direction,
  neighbourOf,
  type PaneId,
  type PaneLayout,
  panesIn,
  withoutPane,
  withPane,
  withShare,
} from "../model/paneLayout";
import { jointsToRepeat } from "../model/joints";
import { itemsOf, type Mode, modeOf, MODES, type ProjectItem } from "../model/projectItems";
import { clearItems } from "./itemSelection";
import { useStoreOfActive } from "./pane";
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
  | { type: "insert_board" }
  | { type: "place_instance"; instance: InstanceId }
  | { type: "exchange_part"; instance: InstanceId }
  | { type: "repeat_instance"; instance: InstanceId }
  | { type: "add_joint" }
  | { type: "edit_joint"; joint: JointId }
  | { type: "interference" }
  | { type: "boxed_components" }
  | { type: "weight" }
  | { type: "bill_of_materials" };

interface Pane {
  /** Nothing when the project has none of the kind that the mode is about. */
  document: DocumentRef | null;
  mode: Mode;
  /** Of a pane that is only watched, what the user goes on with on the way back. */
  task: Task;
}

/** What is open in the active pane, and beside it. */
interface WorkspaceState extends Pane {
  /** What was open last in each mode. It can have been deleted since. */
  latest: Partial<Record<Mode, DocumentRef>>;
  active: PaneId;
  /** The panes that are only watched. */
  others: Record<PaneId, Pane>;
  layout: PaneLayout;
}

const IDLE: Task = { type: "none" };
const NO_PROJECT: WorkspaceState = {
  document: null,
  mode: "part",
  task: IDLE,
  latest: {},
  active: 1,
  others: {},
  layout: 1,
};
/** With more, none has enough room to work in. */
export const MOST_PANES = 4;

export const workspace = createStore(NO_PROJECT);

const useWorkspace = <S>(select: (state: WorkspaceState) => S): S => useStore(workspace, select);
const paneIn = (state: WorkspaceState, id: PaneId): Pane => state.others[id] ?? state;

export const useTask = () => useStoreOfActive(workspace, NO_PROJECT, (state) => state.task);
export const useDocument = () => useWorkspace((state) => state.document);
export const useMode = () => useWorkspace((state) => state.mode);
export const useActivePane = () => useWorkspace((state) => state.active);
export const usePaneLayout = () => useWorkspace((state) => state.layout);
export const useDocumentIn = (pane: PaneId) => useWorkspace((state) => paneIn(state, pane).document);
export const useModeIn = (pane: PaneId) => useWorkspace((state) => paneIn(state, pane).mode);

export const documentIn = (state: WorkspaceState, pane: PaneId): DocumentRef | null => paneIn(state, pane).document;

/** Of documents of one kind the one that a pane shows, or else the one that was open last, or else the first. */
export function nearestOf<T extends { id: string }>(type: DocumentRef["type"], documents: T[]): T | undefined {
  const near = [...shownDocuments(), workspace.get().latest[modeOf(type)]];
  return near.flatMap((one) => documents.find(({ id }) => id === one?.id) ?? [])[0] ?? documents[0];
}

/** What is open in all panes. */
export function shownDocuments(): DocumentRef[] {
  const state = workspace.get();
  return [state, ...Object.values(state.others)].flatMap(({ document }) => document ?? []);
}

function show(change: Partial<WorkspaceState>): void {
  const { document } = change;
  const { latest } = workspace.get();
  workspace.set({
    task: IDLE,
    latest: document ? { ...latest, [modeOf(document.type)]: document } : latest,
    ...change,
  });
  clearSelection();
  clearItems();
}

/** Opens it in the active pane. */
export const openDocument = (document: DocumentRef) => show({ document, mode: modeOf(document.type) });

export const closeDocuments = () => show(NO_PROJECT);

const activePane = ({ document, mode, task }: WorkspaceState): Pane => ({ document, mode, task });

let latestPane = NO_PROJECT.active;

/** Puts another pane beside the active one, or below it, and goes on there with the same document. */
export function splitView(direction: Direction): void {
  const state = workspace.get();
  const { document, mode, active, others, layout } = state;
  if (panesIn(layout).length >= MOST_PANES) return;
  latestPane += 1;
  show({
    document,
    mode,
    active: latestPane,
    others: { ...others, [active]: activePane(state) },
    layout: withPane(layout, active, direction, latestPane),
  });
}

/** From now on the tabs, the tools and the panels on both sides are about this pane. */
export function activatePane(pane: PaneId): void {
  const state = workspace.get();
  const { [pane]: next, ...others } = state.others;
  if (next) show({ ...next, active: pane, others: { ...others, [state.active]: activePane(state) } });
}

/** Goes to the pane that shows it already, or opens it in the active one. */
export function turnToDocument(document: DocumentRef): void {
  const state = workspace.get();
  const pane = panesIn(state.layout).find((id) => documentIn(state, id)?.id === document.id);
  if (pane === undefined) openDocument(document);
  else activatePane(pane);
}

/** The last one stays. */
export function closePane(pane: PaneId): void {
  const { active, layout } = workspace.get();
  const neighbour = neighbourOf(layout, pane);
  const left = withoutPane(layout, pane);
  if (neighbour === undefined || left === undefined) return;
  if (pane === active) activatePane(neighbour);
  const { [pane]: _, ...others } = workspace.get().others;
  workspace.set({ others, layout: left });
}

/** `share` is what the first side of the divider gets of the room of both, from 0 to 1. */
export const moveDivider = (split: PaneId, share: number) =>
  workspace.set(({ layout }) => ({ layout: withShare(layout, split, share) }));

/** Goes back to what was open last in this mode, or to the first there is. */
export function openMode(mode: Mode): void {
  const { mode: current, latest } = workspace.get();
  const project = session.get().snapshot?.project;
  if (!project || mode === current) return;
  const last = latest[mode];
  const document = last && exists(project, last) ? last : firstOf(project, mode);
  if (document) openDocument(document);
  else show({ document: null, mode });
}

/** For answers that can come late: whether the user still looks at this document. */
export const isOpenDocument = (id: string): boolean => workspace.get().document?.id === id;
export const startTask = (task: Task) => workspace.set({ task });
export const endTask = () => workspace.set({ task: IDLE });

/** For answers that can come late: leaves `task` only where the user is still in it, also in a pane that is watched. */
export function finishTask(task: Task): void {
  if (workspace.get().task === task) return endTask();
  workspace.set(({ others }) => ({
    others: Object.fromEntries(
      Object.entries(others).map(([id, pane]) => [id, pane.task === task ? { ...pane, task: IDLE } : pane]),
    ),
  }));
}

/** What a pane shows after a change. Drops a document or task whose subject is gone, for example after an undo. */
function reconciled(pane: Pane, project: Project, previous: Project | undefined): Pane {
  const { document, mode, task } = pane;
  if (document && exists(project, document)) {
    return isPossible(task, project, document) ? pane : { ...pane, task: IDLE };
  }
  // Whoever has chosen a mode with nothing in it stays there while something else changes.
  const mayLeave = document !== null || !previous || !firstDocument(previous);
  const next = firstOf(project, mode) ?? (mayLeave ? firstDocument(project) : undefined);
  if (next) return { document: next, mode: modeOf(next.type), task: IDLE };
  return document ? { document: null, mode, task: IDLE } : pane;
}

function isPossible(task: Task, { parts, assemblies }: Project, document: DocumentRef): boolean {
  const assembly = assemblies.find(({ id }) => id === document.id);
  switch (task.type) {
    case "edit_feature":
    case "sketch":
      return parts.find(({ id }) => id === document.id)?.features.some(({ id }) => id === task.feature) ?? false;
    case "edit_joint":
      return assembly?.joints.some(({ id }) => id === task.joint) ?? false;
    case "place_instance":
    case "exchange_part":
      return assembly?.instances.some(({ id }) => id === task.instance) ?? false;
    case "repeat_instance":
      return assembly !== undefined && jointsToRepeat(assembly, task.instance).length > 0;
    default:
      return true;
  }
}

function reconcileWorkspace(snapshot: Snapshot | null, previous: Snapshot | null): void {
  if (!snapshot) return closeDocuments();
  const follow = (pane: Pane) => reconciled(pane, snapshot.project, previous?.project);
  const state = workspace.get();
  const watched = Object.entries(state.others).map(([id, pane]) => [id, pane, follow(pane)] as const);
  if (watched.some(([, before, after]) => before !== after)) {
    workspace.set({ others: Object.fromEntries(watched.map(([id, , after]) => [id, after])) });
  }
  const active = follow(state);
  if (active.document !== state.document) show(active);
  else if (active.task !== state.task) endTask();
}

const exists = (project: Project, { type, id }: DocumentRef): boolean =>
  itemsOf(project, type).some((document) => document.id === id);

function firstOf(project: Project, mode: Mode): DocumentRef | undefined {
  const [first] = itemsOf(project, mode);
  return first && { type: mode, id: first.id };
}

/** Symbols and footprints only come along with something else, so they are never opened on their own. */
const firstDocument = (project: Project): DocumentRef | undefined =>
  MODES.map((mode) => firstOf(project, mode)).find((document) => document !== undefined);

let seen: Snapshot | null = null;
session.subscribe(() => {
  const { snapshot } = session.get();
  if (snapshot === seen) return;
  const previous = seen;
  seen = snapshot;
  reconcileWorkspace(snapshot, previous);
});
