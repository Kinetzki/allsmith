import type { AgentStatus, Settings } from "../shared/contract";
import { type Failure, toFailure } from "../shared/ipc/failure";
import { createStore, useStore } from "../shared/state/store";

/** What the user has to answer before anything else happens. */
export type Question =
  /** `proceed` continues with whatever would lose the unsaved work. */
  | { type: "unsaved"; proceed(discard: boolean): Promise<void> }
  /** `saveAfter` is there when a save has to wait for the answer. */
  | { type: "recovery"; saveAfter?: () => Promise<void> }
  /** Restoring would replace what another program wrote into `files`. */
  | { type: "restore_over_changes"; files: string[]; saveAfter?: () => Promise<void> }
  | { type: "external_change"; files: string[] }
  | { type: "settings" };

interface Notice {
  tone: "error" | "warning" | "info";
  text: string;
}

interface ShellState {
  settings: Settings | null;
  agents: AgentStatus | null;
  question: Question | null;
  notice: Notice | null;
  /** A recent project that could not be opened, with the reason. */
  failedRecent: { folder: string; failure: Failure } | null;
  /** A project is being opened, closed or reloaded, which can take a while. */
  isSwitching: boolean;
}

export const shell = createStore<ShellState>({
  settings: null,
  agents: null,
  question: null,
  notice: null,
  failedRecent: null,
  isSwitching: false,
});

export const useShell = <S>(select: (state: ShellState) => S): S => useStore(shell, select);

export const ask = (question: Question) => shell.set({ question });
export const closeQuestion = () => shell.set({ question: null });
/** Another question may have taken its place meanwhile. */
export const closeQuestionOf = (type: Question["type"]) => {
  if (shell.get().question?.type === type) closeQuestion();
};
export const inform = (text: string) => shell.set({ notice: { tone: "info", text } });
export const warn = (text: string) => shell.set({ notice: { tone: "warning", text } });
export const complain = (cause: unknown) => shell.set({ notice: { tone: "error", text: toFailure(cause).message } });
export const dismissNotice = () => shell.set({ notice: null });

/** Runs something the user started from a menu, where no form can show what went wrong. */
export async function attempt(work: () => Promise<unknown>): Promise<void> {
  try {
    await work();
  } catch (cause) {
    complain(cause);
  }
}
