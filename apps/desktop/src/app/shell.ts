import type { KicadRemarks } from "../features/panels";
import type {
  AgentStatus,
  BoardId,
  Exported,
  ExportFormat,
  ExportTarget,
  JlcpcbKind,
  LeftOut,
  Problem,
  Settings,
} from "../shared/contract";
import { type Failure, toFailure } from "../shared/ipc/failure";
import { createStore, useStore } from "../shared/state/store";

/** What a 3D printer reads: a file for each part, or one for all of them. */
export type PartFormat = Extract<ExportFormat, "stl" | "3mf">;

/** What boards are made from. */
export type BoardFormat = Extract<ExportFormat, "fabrication" | "jlcpcb">;

/** Files to make it were refused. `problems` are the first of all errors of the board and its circuit. */
export interface RefusedBoard {
  board: BoardId;
  /** What the question calls it. */
  name: string;
  total: number;
  problems: Problem[];
}

/** What the user has to know about the files of a board. */
export type FilesOfBoard = Pick<Exported, "path" | "without_number" | "by_hand" | "copper" | "too_fine">;

/** What the user has to answer or read before anything else happens. */
export type Question =
  /** `proceed` continues with whatever would lose the unsaved work. */
  | { type: "unsaved"; proceed(discard: boolean): Promise<void> }
  /** `saveAfter` is there when a save has to wait for the answer. */
  | { type: "recovery"; saveAfter?: () => Promise<void> }
  /** Restoring would replace what another program wrote into `files`. */
  | { type: "restore_over_changes"; files: string[]; saveAfter?: () => Promise<void> }
  | { type: "external_change"; files: string[] }
  | { type: "kicad_remarks"; remarks: KicadRemarks }
  /** What a file with symbols or a footprint has that the project cannot have. */
  | { type: "left_out_of_parts"; left_out: LeftOut[] }
  | { type: "left_out_for_kicad"; path: string; left_out: LeftOut[] }
  /** Simulation models of the library that cannot be used. */
  | { type: "models_left_out"; left_out: LeftOut[] }
  /** `failure` names the folder and what is wrong with it, `retry` lets the user choose another one. */
  | { type: "folder_refused"; title: string; failure: Failure; retry(): Promise<void> }
  | { type: "board_problems"; refused: RefusedBoard[]; exportAnyway(): Promise<void> }
  | { type: "parts_to_export"; format: PartFormat }
  | { type: "boards_to_export"; format: BoardFormat }
  /** Which parts JLCPCB solders. `goOn` writes the files. */
  | { type: "parts_for_jlcpcb"; board: BoardId; kinds: JlcpcbKind[]; goOn(): Promise<void> }
  /** `path` is the folder of the only board, or the one with a folder for each. */
  | { type: "files_for_jlcpcb"; path: string; boards: FilesOfBoard[] }
  | { type: "settings" };

/** What KiCad has files for, too. */
export type ElectronicsRef = Extract<ExportTarget, { type: "circuit" | "board" }>;

interface Notice {
  tone: "error" | "warning" | "info";
  text: string;
  /** What the user can do about it. */
  action?: NoticeAction | undefined;
}

export interface NoticeAction {
  label: string;
  run(): void;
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
export const inform = (text: string, action?: NoticeAction) => shell.set({ notice: { tone: "info", text, action } });
export const warn = (text: string, action?: NoticeAction) => shell.set({ notice: { tone: "warning", text, action } });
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
