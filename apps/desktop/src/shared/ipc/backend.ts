import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type {
  AgentStatus,
  AssemblyId,
  BomRow,
  ChangeOutcome,
  Command,
  DrawingId,
  DrawingSheet,
  ExportFormat,
  ExportTarget,
  Interference,
  ModelRef,
  PartId,
  PartState,
  PartTopology,
  ProjectInfo,
  RecoveryAnswer,
  SessionEvent,
  Settings,
  Snapshot,
  Theme,
  Warning,
} from "../contract";
import { toFailure } from "./failure";
import { decodeSceneChanges } from "./scene";

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (cause) {
    throw toFailure(cause);
  }
}

/** The only way from the window to the app. `null` answers mean the user cancelled a dialog. */
export const backend = {
  project: {
    current: () => call<ProjectInfo | null>("project_current"),
    create: (discard: boolean) => call<ProjectInfo | null>("project_create", { discard }),
    openFolder: (discard: boolean) => call<ProjectInfo | null>("project_open_folder", { discard }),
    openRecent: (folder: string, discard: boolean) => call<ProjectInfo>("project_open_recent", { folder, discard }),
    reload: () => call<ProjectInfo>("project_reload"),
    close: (discard: boolean) => call<null>("project_close", { discard }),
    save: () => call<null>("project_save"),
    recover: (answer: RecoveryAnswer) => call<Warning[]>("project_recover", { answer }),
  },
  change: {
    apply: (commands: Command[], label?: string) =>
      call<ChangeOutcome>("change_apply", { commands, label: label ?? null }),
    preview: (part: PartId, commands: Command[]) => call<PartState>("change_preview", { part, commands }),
    undo: () => call<ChangeOutcome>("change_undo"),
    redo: () => call<ChangeOutcome>("change_redo"),
    cancelTransaction: () => call<null>("change_cancel_transaction"),
  },
  query: {
    snapshot: () => call<Snapshot>("query_snapshot"),
    topology: (part: PartId) => call<PartTopology>("query_topology", { part }),
    interference: (assembly: AssemblyId) => call<Interference[]>("query_interference", { assembly }),
    billOfMaterials: (assembly: AssemblyId) => call<BomRow[]>("query_bill_of_materials", { assembly }),
    sceneChanges: async (model: ModelRef, known: Record<string, string>) => {
      const buffer = await call<ArrayBuffer>("scene_changes", { model, known });
      try {
        return decodeSceneChanges(buffer);
      } catch (cause) {
        throw toFailure(cause);
      }
    },
    drawing: (drawing: DrawingId) => call<DrawingSheet>("drawing_render", { drawing }),
  },
  exchange: {
    importStep: (part: PartId | null) => call<ChangeOutcome | null>("exchange_import_step", { part }),
    exportTo: (target: ExportTarget, format: ExportFormat) =>
      call<string | null>("exchange_export", { target, format }),
  },
  settings: {
    get: () => call<Settings>("settings_get"),
    setTheme: (theme: Theme) => call<Settings>("settings_set_theme", { theme }),
    forgetProject: (folder: string) => call<Settings>("settings_forget_project", { folder }),
  },
  agent: {
    status: () => call<AgentStatus>("agent_status"),
    setEnabled: (enabled: boolean) => call<AgentStatus>("agent_set_enabled", { enabled }),
  },
  window: {
    close: (discard: boolean) => call<null>("window_close", { discard }),
    /** Without it, the app asks about unsaved work in a dialog of its own. */
    isAsking: () => call<null>("window_is_asking"),
  },
  on: {
    session: (handle: (event: SessionEvent) => void) =>
      listen<SessionEvent>("session", ({ payload }) => handle(payload)),
    closeRequested: (handle: () => void) => listen("close-requested", handle),
    /** The user has answered the app's own question and stays. */
    closeCancelled: (handle: () => void) => listen("close-cancelled", handle),
  },
};
