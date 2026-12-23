import type {
  ChangedItem,
  ChangeOutcome,
  Command,
  PartId,
  ProjectInfo,
  RecoveryAnswer,
  SessionEvent,
  Snapshot,
} from "../contract";
import { backend } from "../ipc/backend";
import { createStore, useStore } from "./store";

interface AgentChange {
  revision: number;
  label: string;
}

interface SessionState {
  project: ProjectInfo | null;
  snapshot: Snapshot | null;
  /** Rises when the whole model may have been replaced: open, reload, recover. */
  epoch: number;
  /** Operations of the user that the session has not answered yet. */
  pending: number;
  /** Label of the agent script that other edits are waiting for. */
  agentRunning: string | null;
  /** The latest change, as long as it came from an agent. */
  agentChange: AgentChange | null;
}

type ChangedListener = (changed: ChangedItem[], revision: number) => void;

const NO_PROJECT = { project: null, snapshot: null, agentRunning: null, agentChange: null };

export const session = createStore<SessionState>({ ...NO_PROJECT, epoch: 0, pending: 0 });

export const useSession = <S>(select: (state: SessionState) => S): S => useStore(session, select);
export const useProject = () => useSession((state) => state.snapshot?.project ?? null);

const changedListeners = new Set<ChangedListener>();

/** Tells what was changed, by anyone, after the snapshot was refreshed. */
export function onChanged(listener: ChangedListener): () => void {
  changedListeners.add(listener);
  return () => changedListeners.delete(listener);
}

let refreshing: Promise<void> | null = null;
let refreshAgain = false;

/** Fetches the current snapshot. Calls that overlap share one more fetch. */
function refresh(): Promise<void> {
  if (refreshing) {
    refreshAgain = true;
    return refreshing;
  }
  refreshing = (async () => {
    try {
      do {
        refreshAgain = false;
        const snapshot = await backend.query.snapshot();
        if (session.get().project) session.set({ snapshot });
      } while (refreshAgain);
    } finally {
      refreshing = null;
    }
  })();
  return refreshing;
}

export async function enterProject(project: ProjectInfo): Promise<void> {
  session.set({ ...NO_PROJECT, project });
  await refresh();
  session.set((state) => ({ epoch: state.epoch + 1 }));
}

export function leaveProject(): void {
  latestChange = Promise.resolve();
  session.set(NO_PROJECT);
}

export async function recover(answer: RecoveryAnswer): Promise<void> {
  await backend.project.recover(answer);
  const { project } = session.get();
  if (!project) return;
  const settled: ProjectInfo = { ...project, recovery: "none" };
  if (answer !== "discard") return enterProject(settled);
  session.set({ project: settled });
  await refresh();
}

/** Resolves when the window shows the result, not merely when the session accepted it. */
async function userChange<T extends ChangeOutcome | null>(change: () => Promise<T>): Promise<T> {
  session.set((state) => ({ pending: state.pending + 1 }));
  try {
    const outcome = await change();
    await refresh();
    return outcome;
  } finally {
    session.set((state) => ({ pending: state.pending - 1 }));
  }
}

let latestChange: Promise<unknown> = Promise.resolve();

/**
 * Sends the user's changes in the order they were asked for, so that undo takes back the last one
 * and saving includes it.
 */
function inTurn<T>(change: () => Promise<T>): Promise<T> {
  const answer = latestChange.then(change, change);
  latestChange = answer;
  return answer;
}

export const apply = (commands: Command[], label?: string) =>
  userChange(() => inTurn(() => backend.change.apply(commands, label)));
export const undo = () => userChange(() => inTurn(backend.change.undo));
export const redo = () => userChange(() => inTurn(backend.change.redo));
/** Asks for the file. Without a part the geometry becomes a new one. */
export const importStep = (part: PartId | null) => userChange(() => backend.exchange.importStep(part));

export async function save(): Promise<void> {
  await inTurn(backend.project.save);
  await refresh();
}

export function dismissAgentChange(): void {
  session.set({ agentChange: null });
}

export async function handleSessionEvent(event: SessionEvent): Promise<void> {
  switch (event.type) {
    case "transaction_started":
      session.set({ agentRunning: event.actor === "agent" ? event.label : null });
      return;
    case "transaction_ended":
      session.set({ agentRunning: null });
      return;
    case "saved":
      await refresh();
      return;
    case "changed":
      session.set({
        agentChange: event.actor === "agent" ? { revision: event.revision, label: event.label } : null,
      });
      await refresh();
      for (const listener of [...changedListeners]) listener(event.changed, event.revision);
  }
}
