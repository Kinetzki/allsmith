import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";

import type {
  Actor,
  AgentStatus,
  ChangedItem,
  ChangeOutcome,
  Command,
  FeatureStatus,
  HistoryStep,
  ModelRef,
  Part,
  PartState,
  Project,
  ProjectInfo,
  RecoveryAnswer,
  Settings,
  SessionError,
  SessionEvent,
  Snapshot,
  Warning,
} from "../shared/contract";
import { applyCommand, find } from "./commands";
import { encodeSceneChanges, type PlacedSolid } from "./encodeScene";
import { renderSheet } from "./renderSheet";
import { sketchPlane } from "./sketchPlane";
import { solidsOf } from "./solids";

type Args = Record<string, unknown>;

interface Version {
  project: Project;
  step: HistoryStep;
}

const FOLDER = "C:\\Projects\\Bracket";
/** These go to the session, which exists only while a project is open. */
const FOR_THE_SESSION = /^(change|drawing|exchange|query|scene)_|^project_(recover|reload|save)$/;

/**
 * Answers the window's calls without the real app, for tests and for the browser. It keeps
 * documents and undo steps like the session does and refuses what the app refuses, but only
 * knows plates with holes.
 */
export class FakeBackend {
  readonly calls: { command: string; args: Args }[] = [];
  /** Commands that were asked to be applied, in order, refused ones included. */
  readonly applied: { commands: Command[]; label: string | null }[] = [];
  /** States that the stand-in cannot work out on its own. */
  readonly statuses = new Map<string, FeatureStatus>();
  /** Changes a part's state the way the constraint solver would. */
  solve: (part: Part, state: PartState) => void = () => undefined;
  settings: Settings = { theme: "system", agent_access: false, recent: [FOLDER] };
  info: ProjectInfo | null;
  project: Project;
  revision = 1;
  dirty = false;
  /** Whether unsaved work can be written down for recovery after a crash. */
  isProtecting = true;
  /** What another program wrote since the work that waits for recovery was recorded. */
  changedOutside: string[] = [];

  private readonly answers = new Map<string, (args: Args) => unknown>();
  private undoSteps: Version[] = [];
  private redoSteps: Version[] = [];
  /** What is on disk. */
  private saved: Project;

  constructor(project: Project, isOpen = true) {
    this.project = project;
    this.saved = project;
    this.info = isOpen ? { folder: FOLDER, recovery: "none", is_drive_fragile: false } : null;
  }

  install(): this {
    mockIPC((command, payload) => this.answer(command, (payload ?? {}) as Args), { shouldMockEvents: true });
    return this;
  }

  /** Replaces the answer to a command until told otherwise. */
  on(command: string, answer: (args: Args) => unknown): void {
    this.answers.set(command, answer);
  }

  off(command: string): void {
    this.answers.delete(command);
  }

  refuse(command: string, error: Partial<SessionError> & Pick<SessionError, "code">): void {
    this.on(command, () => {
      throw { message: "It was refused.", details: null, ...error };
    });
  }

  count(command: string): number {
    return this.calls.filter((call) => call.command === command).length;
  }

  emit(event: SessionEvent): Promise<void> {
    return emit("session", event);
  }

  /** A change by anyone, as the session would commit it. */
  change(actor: Actor, commands: Command[], label = commands[0]?.type.replaceAll("_", " ") ?? "change"): ChangeOutcome {
    const project = structuredClone(this.project);
    const changed = commands.map((command) => applyCommand(project, structuredClone(command)));
    this.undoSteps.push({ project: this.project, step: { label, actor } });
    this.redoSteps = [];
    return this.commit(project, actor, label, changed);
  }

  snapshot(): Snapshot {
    const { project, revision, dirty } = this;
    return {
      revision,
      dirty,
      unprotected: dirty && !this.canProtect(),
      project: structuredClone(project),
      parts: Object.fromEntries(project.parts.map((part) => [part.id, this.stateOf(part)])),
      assemblies: Object.fromEntries(
        project.assemblies.map(({ id, instances }) => [
          id,
          {
            placements: Object.fromEntries(instances.map(({ id, placement }) => [id, placement])),
            broken_joints: {},
            missing_parts: instances.filter(({ part }) => !project.parts.some(({ id }) => id === part)).map(({ id }) => id),
          },
        ]),
      ),
      undo: this.undoSteps.at(-1)?.step ?? null,
      redo: this.redoSteps.at(-1)?.step ?? null,
    };
  }

  private commit(project: Project, actor: Actor, label: string, changed: ChangedItem[]): ChangeOutcome {
    this.project = project;
    this.revision += 1;
    this.dirty = true;
    void this.emit({ type: "changed", revision: this.revision, actor, label, changed });
    return { revision: this.revision, changed, failures: [], skipped: [], warnings: this.warnings() };
  }

  private canProtect(): boolean {
    return this.isProtecting && this.info?.recovery !== "damaged";
  }

  private warnings(): Warning[] {
    return this.canProtect() ? [] : ["RECOVERY_UNAVAILABLE"];
  }

  private travel(direction: "Undo" | "Redo"): ChangeOutcome {
    this.refuseBeforeRecovery();
    const isUndo = direction === "Undo";
    const [from, to] = isUndo ? [this.undoSteps, this.redoSteps] : [this.redoSteps, this.undoSteps];
    const version = from.pop();
    if (!version) {
      throw refusal(isUndo ? "NOTHING_TO_UNDO" : "NOTHING_TO_REDO", `there is nothing to ${direction.toLowerCase()}`);
    }
    to.push({ project: this.project, step: version.step });
    const { parts, assemblies, drawings } = version.project;
    const changed: ChangedItem[] = [
      ...parts.map(({ id }) => ({ type: "part", id }) as const),
      ...assemblies.map(({ id }) => ({ type: "assembly", id }) as const),
      ...drawings.map(({ id }) => ({ type: "drawing", id }) as const),
    ];
    return this.commit(version.project, "user", `${direction}: ${version.step.label}`, changed);
  }

  private refuseBeforeRecovery(): void {
    if (this.info?.recovery === "available") throw refusal("RECOVERY_PENDING", "the unsaved work comes first");
  }

  private refuseToLoseWork(discard: unknown): void {
    if (this.dirty && discard !== true) throw refusal("INVALID_ARGS", "the open project has unsaved changes");
  }

  private stateOf(part: Part): PartState {
    const bodies = solidsOf(part).map(({ topology }) => topology);
    const state: PartState = {
      features: {},
      bodies: bodies.map(({ body }) => body),
      sketch_points: {},
      sketch_radii: {},
      sketch_planes: {},
    };
    for (const { id, kind } of part.features) {
      state.features[id] = this.statuses.get(id) ?? { type: "ok", under_constrained: [] };
      if (kind.type !== "sketch") continue;
      const { entities, constraints } = kind.sketch;
      if (constraints.length === 0 && !this.statuses.has(id)) {
        state.features[id] = { type: "ok", under_constrained: entities.map((entity) => entity.id) };
      }
      const plane = sketchPlane(kind.sketch.plane, { bodies });
      if (plane) state.sketch_planes[id] = plane;
      state.sketch_points[id] = {};
      state.sketch_radii[id] = {};
      for (const { id: entity, geometry } of entities) {
        if (geometry.type === "point") state.sketch_points[id][entity] = geometry.at;
        if (geometry.type === "circle") state.sketch_radii[id][entity] = geometry.radius;
      }
    }
    this.solve(part, state);
    return state;
  }

  private sceneOf(model: ModelRef): (PlacedSolid & { hash: string })[] {
    const { parts, assemblies } = this.project;
    const bodies = (partId: string, prefix: string, placement: PlacedSolid["placement"]) => {
      const part = parts.find(({ id }) => id === partId);
      if (!part && model.type === "part") throw refusal("NOT_FOUND", `part ${partId} does not exist`);
      return (part ? solidsOf(part) : []).map((solid) => {
        const { feature, index } = solid.topology.body;
        const hash = hashOf(JSON.stringify([solid.positions, placement]));
        return { id: `${prefix}${feature}:${index}`, hash, solid, placement };
      });
    };
    if (model.type === "part") return bodies(model.id, "", undefined);
    return find(assemblies, model.id).instances.flatMap(({ id, part, placement }) => bodies(part, `${id}/`, placement));
  }

  private sceneChanges(model: ModelRef, known: Record<string, string>): ArrayBuffer {
    const scene = this.sceneOf(model);
    const header = { revision: this.revision, bodies: scene.map(({ id, hash }) => ({ id, hash })) };
    return encodeSceneChanges(header, scene.filter(({ id, hash }) => known[id] !== hash));
  }

  private agentStatus(): AgentStatus {
    const { agent_access: enabled } = this.settings;
    const setup_command = this.info && `claude mcp add allsmith -- "C:\\allsmith\\cad-mcp.exe" --project "${this.info.folder}"`;
    return { enabled, listening: enabled && this.info !== null, error: null, setup_command };
  }

  private recover(answer: RecoveryAnswer): Warning[] {
    if (answer !== "discard" && this.info?.recovery === "damaged") {
      throw refusal("CORRUPT_FILE", "The record cannot be read.");
    }
    if (answer === "restore" && this.changedOutside.length > 0) {
      const message = "files changed after the unsaved work was recorded";
      throw refusal("EXTERNAL_CHANGE_CONFLICT", message, { files: this.changedOutside });
    }
    if (this.info) this.info = { ...this.info, recovery: "none" };
    if (answer !== "discard") {
      this.change("user", [{ type: "rename_project", name: "Recovered" }], "Recover unsaved work");
    }
    return this.warnings();
  }

  private open(folder: string): ProjectInfo {
    Object.assign(this, { project: this.saved, revision: this.revision + 1, dirty: false, undoSteps: [], redoSteps: [] });
    const recent = [folder, ...this.settings.recent.filter((known) => known !== folder)];
    this.settings = { ...this.settings, recent };
    const recovery = this.info?.folder === folder ? this.info.recovery : "none";
    this.info = { folder, recovery, is_drive_fragile: false };
    return this.info;
  }

  private answer(command: string, args: Args): unknown {
    this.calls.push({ command, args });
    if (command === "change_apply") {
      this.applied.push({ commands: args.commands as Command[], label: args.label as string | null });
    }
    const prepared = this.answers.get(command);
    return prepared ? prepared(args) : this.usual(command, args);
  }

  private usual(command: string, args: Args): unknown {
    if (!this.info && FOR_THE_SESSION.test(command)) throw refusal("NOT_FOUND", "no project is open");
    const { parts, assemblies, drawings, units } = this.project;
    switch (command) {
      case "project_current":
        return this.info;
      case "project_create":
      case "project_open_folder":
        this.refuseToLoseWork(args.discard);
        return this.open(FOLDER);
      case "project_open_recent": {
        const folder = args.folder as string;
        if (!this.settings.recent.includes(folder)) throw refusal("INVALID_ARGS", "that project is not in the recent list");
        this.refuseToLoseWork(args.discard);
        return this.open(folder);
      }
      case "project_reload":
        return this.open(this.info?.folder ?? FOLDER);
      case "project_close":
      case "window_close":
        this.refuseToLoseWork(args.discard);
        this.info = null;
        this.dirty = false;
        return null;
      case "window_is_asking":
        return null;
      case "project_recover":
        return this.recover(args.answer as RecoveryAnswer);
      case "project_save":
        if (this.info?.recovery !== "none") throw refusal("RECOVERY_PENDING", "the recovery record comes first");
        this.saved = this.project;
        this.dirty = false;
        void this.emit({ type: "saved", revision: this.revision });
        return null;
      case "change_apply":
        this.refuseBeforeRecovery();
        return this.change("user", args.commands as Command[], (args.label as string | null) ?? undefined);
      case "change_preview": {
        const project = structuredClone(this.project);
        for (const each of args.commands as Command[]) applyCommand(project, structuredClone(each));
        return this.stateOf(find(project.parts, args.part as string));
      }
      case "change_undo":
        return this.travel("Undo");
      case "change_redo":
        return this.travel("Redo");
      case "change_cancel_transaction":
        return null;
      case "query_snapshot":
        return this.snapshot();
      case "query_topology": {
        const bodies = solidsOf(find(parts, args.part as string)).map(({ topology }) => topology);
        return { revision: this.revision, topology: { bodies } };
      }
      case "query_interference":
        find(assemblies, args.assembly as string);
        return [];
      case "query_bill_of_materials": {
        const { instances } = find(assemblies, args.assembly as string);
        const quantity = (id: string) => instances.filter(({ part }) => part === id).length;
        return parts.map(({ id, name }) => ({ part: id, name, quantity: quantity(id) })).filter((row) => row.quantity > 0);
      }
      case "scene_changes":
        return this.sceneChanges(args.model as ModelRef, args.known as Record<string, string>);
      case "drawing_render":
        return { revision: this.revision, sheet: renderSheet(find(drawings, args.drawing as string), parts, units) };
      case "exchange_import_step":
        return null;
      case "exchange_export":
        return "C:\\Projects\\Bracket\\bracket.step";
      case "settings_get":
        return this.settings;
      case "settings_set_theme":
        this.settings = { ...this.settings, theme: args.theme as Settings["theme"] };
        return this.settings;
      case "settings_forget_project":
        this.settings = { ...this.settings, recent: this.settings.recent.filter((folder) => folder !== args.folder) };
        return this.settings;
      case "agent_status":
        return this.agentStatus();
      case "agent_set_enabled":
        this.settings = { ...this.settings, agent_access: args.enabled as boolean };
        return this.agentStatus();
      default:
        throw new Error(`The app has no command ${command}.`);
    }
  }
}

const refusal = (code: SessionError["code"], message: string, details: SessionError["details"] = null): SessionError => ({
  code,
  message,
  details,
});

function hashOf(text: string): string {
  let hash = 0;
  for (let index = 0; index < text.length; index += 1) hash = (hash * 31 + text.charCodeAt(index)) | 0;
  return String(hash);
}
