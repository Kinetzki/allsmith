import { mockIPC } from "@tauri-apps/api/mocks";

import type {
  AgentStatus,
  Axis,
  BoardTool,
  CaseChoices,
  ChangeOutcome,
  CheckedItem,
  CircuitStep,
  Command,
  DxfInsertion,
  Exported,
  ExportedAll,
  ExportFormat,
  ExportItem,
  ExportTarget,
  FlatFileUnit,
  FlatShape,
  FolderKind,
  MeasuredThing,
  Member,
  ModelRef,
  Motion,
  NumberOrder,
  PlugName,
  Project,
  ProjectInfo,
  Recorded,
  RecoveryAnswer,
  Repetition,
  SceneRequest,
  Settings,
  SessionError,
  ShapeRef,
  ShownModel,
  SketchEdit,
  SketchTool,
  StandardKind,
  TrackRequest,
  Warning,
} from "../shared/contract";
import { isPort, portStatus } from "./agentPort";
import { boxesOf, interferenceIn } from "./assemblyBodies";
import { boardInNumbers } from "./boardFigures";
import { planOfCase } from "./cases";
import { applyCommand } from "./commands";
import { FakeDxf } from "./dxfFiles";
import { equalGroups } from "./equalGroups";
import { cutInto, exportedAllInto, exportedInto, jlcpcbKinds, printedInto } from "./exporting";
import { FakeSession } from "./fakeSession";
import { find } from "./lists";
import { measuredIn } from "./measuring";
import { billOf, topologyOf } from "./members";
import { modelScene } from "./modelScene";
import { liftedFrom } from "./moving";
import { netOnPage } from "./nets";
import { renumbered } from "./numbering";
import { FakeLibrary } from "./ownLibrary";
import { FakeShapes } from "./ownShapes";
import { netOnBoard } from "./pads";
import { cableBetween, plugsIn } from "./plugs";
import { acceptance, withdrawal } from "./problems";
import { refusal } from "./refusal";
import { renderSheet } from "./renderSheet";
import { FakeRouter } from "./routing";
import { FakeSimulator } from "./simulating";
import { FakeModels, type WantedModel } from "./simulationModels";
import { drawnWith, previewOf, sketchIn } from "./sketchTools";
import { completeUpdate } from "./snapshotUpdate";
import { trackTo } from "./tracking";
import { weightIn } from "./weighing";

type Args = Record<string, unknown>;
type Part = [from: number, to: number] | null;
type MeantProblem = { item: CheckedItem; rule: string; items: string[] };

const FOLDER = "C:\\Projects\\Bracket";
/** These go to the session, which exists only while a project is open. */
const FOR_THE_SESSION = /^(change|drawing|dxf|exchange|flat_scene|library(?!_own)|query|routing|scene|simulation|tool)_|^project_(recover|reload|save)$/;

/**
 * Answers the window's calls without the real app, for tests and for the browser. It refuses what the app
 * refuses, but only knows plates with holes, and of circuits and boards only what it is given. Its library has a
 * few parts.
 */
export class FakeBackend extends FakeSession {
  readonly calls: { command: string; args: Args }[] = [];
  /** Commands that were asked to be applied, in order, refused ones included. */
  readonly applied: { commands: Command[]; label: string | null }[] = [];
  /** Complete updates by the id of the page or board. The stand-in draws none, so others are answered without content. */
  flatScenes = new Map<string, ArrayBuffer>();
  settings: Settings = {
    theme: "system",
    agent_access: false,
    agent_port: { enabled: false, number: 46464 },
    agent_projects: null,
    recent: [FOLDER],
    folders: { library: null, shapes: null },
  };
  agentKey = "0a".repeat(32);
  readonly router = new FakeRouter(this);
  readonly simulator = new FakeSimulator(this);
  readonly models = new FakeModels(this);
  readonly library = new FakeLibrary(this);
  readonly shapes = new FakeShapes(this);
  readonly dxf = new FakeDxf(this);
  /** What the user picks in the dialog for a folder. Nothing when they cancel it. */
  folder: string | null = null;
  /** What another program wrote since the work that waits for recovery was recorded. */
  changedOutside: string[] = [];

  private readonly answers = new Map<string, (args: Args) => unknown>();
  /** What is on disk. */
  private saved: Project;

  constructor(project: Project, isOpen = true) {
    super(project, isOpen ? { folder: FOLDER, recovery: "none", is_drive_fragile: false } : null);
    this.saved = project;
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

  /** What the window has sent may say which revision it was made from. */
  applyAsUser({ commands, label, baseRevision }: Args): ChangeOutcome {
    this.refuseBeforeRecovery();
    if (typeof baseRevision === "number" && baseRevision !== this.revision) {
      throw refusal("STALE_REVISION", `the project is no longer at revision ${baseRevision}; read it again`);
    }
    return this.change("user", commands as Command[], (label as string | null) ?? undefined);
  }

  private refuseToLoseWork(discard: unknown): void {
    if (discard === true) return this.router.giveUp();
    if (this.dirty || this.reserved) throw refusal("UNSAVED_WORK", "the open project has unsaved changes");
  }

  private flatScene(request: SceneRequest): ArrayBuffer {
    const { circuits, boards } = this.project;
    const { id } =
      request.type === "page"
        ? find(find(circuits, request.circuit).pages, request.page)
        : find(boards, request.board);
    return this.flatScenes.get(id) ?? new ArrayBuffer(0);
  }

  private netsOf(request: SceneRequest, items: string[]): (string | null)[] {
    if (request.type === "page") return items.map((item) => netOnPage(this.project, request, item));
    const board = find(this.project.boards, request.board);
    return items.map((item) => netOnBoard(this.project, board, item));
  }

  private export(target: ExportTarget, format: ExportFormat, despiteProblems: boolean): Exported {
    if (format === "fabrication" || format === "jlcpcb") this.checkCanBeMade(target, despiteProblems);
    return exportedInto(FOLDER, this, target, format);
  }

  /** Boards with errors are told all at once. Anything else that is wrong with one of them ends the export at once. */
  private exportAll(items: ExportItem[], format: ExportFormat, despiteProblems: boolean): ExportedAll {
    const boards: object[] = [];
    for (const target of items) {
      try {
        if (target.type === "board") this.checkCanBeMade(target, despiteProblems);
      } catch (cause) {
        const { code, message, details } = cause as SessionError;
        const about = { ...(details as object | null), target };
        if (code !== "BOARD_HAS_PROBLEMS") throw refusal(code, `${find(this.project.boards, target.id).name}: ${message}`, about);
        boards.push(about);
      }
    }
    if (boards.length > 0) throw refusal("BOARD_HAS_PROBLEMS", "some of the boards have errors", { boards });
    return exportedAllInto(FOLDER, this, items, format);
  }

  private useFolder(kind: FolderKind, folder: string | null): Settings {
    const { folders } = this.settings;
    const chosen = kind === "agent_projects" ? { agent_projects: folder } : { folders: { ...folders, [kind]: folder } };
    this.settings = { ...this.settings, ...chosen };
    return this.settings;
  }

  private agentStatus(): AgentStatus {
    const { agent_access: enabled } = this.settings;
    const setup_command = this.info && `claude mcp add allsmith -- "C:\\allsmith\\cad-mcp.exe" --project "${this.info.folder}"`;
    const port = portStatus(this.settings, this.agentKey);
    return { enabled, listening: enabled && this.info !== null, error: null, setup_command, port };
  }

  private usePort(choice: Partial<Settings["agent_port"]>): AgentStatus {
    this.settings = { ...this.settings, agent_port: { ...this.settings.agent_port, ...choice } };
    return this.agentStatus();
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
    this.restart(this.saved);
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

  /** What it answers unless `on` says something else. */
  usual(command: string, args: Args): unknown {
    if (!this.info && FOR_THE_SESSION.test(command)) throw refusal("NOT_FOUND", "no project is open");
    if (command.startsWith("library_")) return this.library.answer(command, args);
    const { assemblies, drawings } = this.project;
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
        return this.applyAsUser(args);
      case "change_draft":
        this.refuseBeforeRecovery();
        return this.draft("user", args.circuit as string, args.steps as CircuitStep[], (args.label as string | null) ?? "Edit");
      case "change_move": {
        this.refuseBeforeRecovery();
        const { board, items, motion, label } = args as { board: string; items: string[]; motion: Motion; label: string | null };
        return this.move("user", board, items, motion, label ?? "Move on board");
      }
      case "change_arrange":
        this.refuseBeforeRecovery();
        return this.arrange("user", args.board as string, args.components as string[] | null);
      case "change_accept_problem": {
        this.refuseBeforeRecovery();
        const { item, note, ...meant } = args as MeantProblem & { note: string };
        const accept = acceptance(item, this.problemsOf(item).problems, meant, note);
        return this.change("user", [accept], "Accept problem");
      }
      case "change_take_back_accepted": {
        this.refuseBeforeRecovery();
        const { item, ...meant } = args as MeantProblem;
        return this.change("user", [withdrawal(item, meant)], "Take back accepted problem");
      }
      case "change_preview": {
        const project = structuredClone(this.project);
        for (const each of args.commands as Command[]) applyCommand(project, structuredClone(each));
        return this.stateOf(find(project.parts, args.part as string));
      }
      case "tool_preview_in_sketch": {
        const { part, sketch, tool } = args as { part: string; sketch: string; tool: SketchTool };
        const before = sketchIn(this.project, part, sketch);
        return previewOf(before, drawnWith(before, tool));
      }
      case "tool_use_in_sketch": {
        this.refuseBeforeRecovery();
        const { part, sketch, points, tool } = args as { part: string; sketch: string; points: SketchEdit[]; tool: SketchTool };
        return this.drawWith("user", part, sketch, points, tool);
      }
      case "tool_take_edges": {
        this.refuseBeforeRecovery();
        const { part, sketch, shapes, construction } = args as {
          part: string; sketch: string; shapes: ShapeRef[]; construction: boolean;
        };
        return this.takeEdges("user", part, sketch, shapes, construction);
      }
      case "dxf_pick":
        return this.dxf.pick();
      case "dxf_read":
        return this.dxf.read(args.path as string, args.unit as FlatFileUnit);
      case "dxf_insert":
        this.refuseBeforeRecovery();
        return this.dxf.insert(args.part as string, args.sketch as string, args.insertion as DxfInsertion);
      case "tool_exchange_part": {
        this.refuseBeforeRecovery();
        const { assembly, instances, part } = args as { assembly: string; instances: string[]; part: string };
        return this.exchangePart("user", assembly, instances, part);
      }
      case "tool_repeat_instance":
        this.refuseBeforeRecovery();
        return this.repeatInstance("user", args.assembly as string, args.repetition as Repetition);
      case "tool_add_standard_part": {
        this.refuseBeforeRecovery();
        const { kind, size, length } = args as { kind: StandardKind; size: string; length: number | null };
        return this.addStandardPart("user", kind, size, length);
      }
      case "tool_make_case":
        this.refuseBeforeRecovery();
        return this.makeCase("user", args.board as string, args.choices as CaseChoices);
      case "tool_use_on_board":
        this.refuseBeforeRecovery();
        return this.workOn("user", args.board as string, args.tool as BoardTool);
      case "change_undo":
        return this.travel("Undo");
      case "change_redo":
        return this.travel("Redo");
      case "change_cancel_transaction":
        return null;
      case "query_snapshot":
        return completeUpdate(this.snapshot());
      case "query_topology":
        return { revision: this.revision, topology: { bodies: topologyOf(this.project, args.of as Member, this.loading) } };
      case "query_interference":
        return interferenceIn(this.project, find(assemblies, args.assembly as string), this.loading, args.gap as number);
      case "query_measure": {
        const { model, a, b } = args as { model: ModelRef; a: MeasuredThing; b: MeasuredThing };
        return measuredIn(this.project, model, [a, b], this.loading);
      }
      case "query_weight":
        return weightIn(this.project, args.model as ModelRef);
      case "query_jlcpcb_kinds": {
        const { board, despiteProblems } = args as { board: string; despiteProblems: boolean };
        this.checkCanBeMade({ type: "board", id: board }, despiteProblems);
        return jlcpcbKinds(this.project, board);
      }
      case "query_boxed_components":
        return boxesOf(this.project, args.model as ShownModel, this.loading);
      case "query_bill_of_materials":
        return billOf(this.project, find(assemblies, args.assembly as string));
      case "query_nets":
        return this.netsOf(args.request as SceneRequest, args.items as string[]);
      case "query_renumbered":
        return renumbered(
          find(this.project.circuits, args.circuit as string),
          args.order as NumberOrder,
          args.only as string[] | null,
        );
      case "query_plugs":
        return plugsIn(this.project);
      case "query_cable":
        return cableBetween(this.project, args.one as PlugName, args.other as PlugName, args.reversed as boolean);
      case "query_lifted":
        return liftedFrom(this.project, args.board as string, args.items as string[]);
      case "query_board_figures":
        return boardInNumbers(this.project, find(this.project.boards, args.board as string));
      case "query_case":
        return planOfCase(this.project, find(this.project.boards, args.board as string), args.choices as CaseChoices);
      case "query_channels":
        return equalGroups(this.project, find(this.project.boards, args.board as string), args.components as string[]);
      case "query_track":
        return trackTo(this.project, args.board as string, args.request as TrackRequest);
      case "query_problem_counts":
        return this.problemCounts();
      case "query_problems":
        return this.problemsOf(args.item as CheckedItem);
      case "scene_changes": {
        const { model, known, exploded } = args as { model: ShownModel; known: Record<string, string>; exploded: boolean };
        return modelScene(this.project, this.revision, model, known, this.loading, exploded);
      }
      case "flat_scene_changes":
        return this.flatScene(args.request as SceneRequest);
      case "routing_start":
        return this.router.start("user", args.board as string);
      case "routing_stop":
        return this.router.stop();
      case "routing_report":
        return this.router.report;
      case "simulation_start":
        return this.simulator.start("user", args.circuit as string, args.testSetup as string);
      case "simulation_stop":
        return this.simulator.stop(args.job as string);
      case "simulation_results":
        return this.simulator.results(args.circuit as string, args.testSetup as string);
      case "simulation_curves": {
        const part = args.part as Part;
        return this.simulator.curvesOf(args.job as string, args.of as Recorded[], part, args.points as number);
      }
      case "simulation_export":
        return this.simulator.exportOf(FOLDER, args.job as string, args.of as Recorded[], args.part as Part);
      case "simulation_parts":
        return this.models.partsOf(args.circuit as string);
      case "simulation_data_sheets":
        return this.models.dataSheets;
      case "simulation_open_models":
        return this.models.picked;
      case "simulation_give_model":
        this.refuseBeforeRecovery();
        return this.models.give(args as unknown as WantedModel);
      case "drawing_render":
        return {
          revision: this.revision,
          sheet: renderSheet(find(drawings, args.drawing as string), this.project, this.loading),
        };
      case "exchange_import_step":
      case "exchange_open_kicad":
        return null;
      case "exchange_import_parts":
        return this.library.importFile();
      case "exchange_add_shape":
        this.refuseBeforeRecovery();
        return this.shapes.add(args.footprint as string);
      case "exchange_use_similar":
        this.refuseBeforeRecovery();
        return this.shapes.use(args.footprints as string[], args.like as string | null);
      case "query_similar_shapes":
        return this.shapes.similarTo(args.footprints as string[]);
      case "query_similar_height":
        return this.shapes.heightOf(args.like as string);
      case "exchange_turn_shape":
        this.refuseBeforeRecovery();
        return this.shapes.turn(args.footprint as string, args.index as number, args.about as Axis | null);
      case "exchange_export":
        return this.export(args.target as ExportTarget, args.format as ExportFormat, args.despiteProblems as boolean);
      case "exchange_export_all":
        return this.exportAll(args.items as ExportItem[], args.format as ExportFormat, args.despiteProblems as boolean);
      case "exchange_export_cutting":
        return cutInto(FOLDER, this, args.shape as FlatShape);
      case "exchange_export_printing":
        return printedInto(FOLDER, this, args.parts as string[]);
      case "settings_get":
        return this.settings;
      case "settings_set_theme":
        this.settings = { ...this.settings, theme: args.theme as Settings["theme"] };
        return this.settings;
      case "settings_choose_folder":
        return this.folder === null ? null : this.useFolder(args.kind as FolderKind, this.folder);
      case "settings_usual_folder":
        return this.useFolder(args.kind as FolderKind, null);
      case "settings_forget_project":
        this.settings = { ...this.settings, recent: this.settings.recent.filter((folder) => folder !== args.folder) };
        return this.settings;
      case "agent_status":
        return this.agentStatus();
      case "agent_set_enabled":
        this.settings = { ...this.settings, agent_access: args.enabled as boolean };
        return this.agentStatus();
      case "agent_set_port_enabled":
        return this.usePort({ enabled: args.enabled as boolean });
      case "agent_set_port_number":
        if (!isPort(args.number as number)) {
          throw refusal("INVALID_ARGS", "the number of the port must be from 1024 to 65535");
        }
        return this.usePort({ number: args.number as number });
      case "agent_renew_key":
        this.agentKey = "0b".repeat(32);
        return this.agentStatus();
      case "agent_answer":
        return null;
      default:
        throw new Error(`The app has no command ${command}.`);
    }
  }
}
