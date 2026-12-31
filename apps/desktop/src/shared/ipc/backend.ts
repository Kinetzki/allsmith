import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type {
  AddedParts,
  AgentQuestion,
  AgentStatus,
  Arranged,
  AssemblyId,
  Axis,
  BoardFigures,
  BoardId,
  BoardTool,
  BoardWork,
  BomRow,
  BoxedComponent,
  Cable,
  CaseChoices,
  CasePlan,
  ChangeOutcome,
  Channels,
  CheckedItem,
  CircuitId,
  CircuitStep,
  Command,
  ComponentId,
  CuttingFile,
  DataSheetKind,
  DrawingId,
  DrawingSheet,
  DxfDrawing,
  DxfInsertion,
  Exchanged,
  Exported,
  ExportedAll,
  ExportFormat,
  ExportItem,
  ExportTarget,
  FeatureId,
  FlatFileUnit,
  FlatShape,
  FolderKind,
  FootprintId,
  GivenModel,
  ImportedParts,
  InsertedDxf,
  InstanceId,
  InterferenceReport,
  JlcpcbKind,
  JobId,
  KnownPlug,
  LibraryItem,
  LibraryRef,
  Lifted,
  MadeCase,
  MadePart,
  MeasuredPair,
  MeasuredThing,
  Member,
  ModelRef,
  ModelSource,
  Motion,
  NetName,
  NewReference,
  NumberOrder,
  OpenedKicad,
  OwnLibrary,
  PartId,
  PartKind,
  PartState,
  PickedDxf,
  PickedModels,
  PlacedShape,
  PlugName,
  PrintingFile,
  ProblemCounts,
  Problems,
  ProjectInfo,
  ProjectPart,
  Query,
  Recorded,
  RecoveryAnswer,
  Repeated,
  Repetition,
  RoutingReport,
  SceneRequest,
  SearchPage,
  SessionEvent,
  Settings,
  ShapeInSight,
  ShapeRef,
  SimilarPart,
  ShownCurves,
  ShownModel,
  ShownTopology,
  SimulatedPart,
  SimulationReport,
  SketchEdit,
  Sketched,
  SketchPreview,
  SketchTool,
  SimulationResults,
  Snapshot,
  SnapshotUpdate,
  StandardKind,
  TestSetupId,
  TakenEdges,
  Theme,
  TrackPreview,
  TrackRequest,
  Turn,
  Warning,
  Weight,
  WindowAnswer,
} from "../contract";
import { toFailure } from "./failure";
import { decodeSceneChanges } from "./scene";
import { toSnapshot } from "./snapshot";

/** Each pin of a simulation model with the number of the component's pin that it is, or `null` if it stays open. */
export type StatedPins = Record<string, string | null>;

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (cause) {
    throw toFailure(cause);
  }
}

/** An answer that lacks something is a failure like a refused call. */
function understand<T>(read: () => T): T {
  try {
    return read();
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
    /** Commands that say which revision they were made from are refused when the project has changed since. */
    apply: (commands: Command[], label?: string, madeFrom?: number) =>
      call<ChangeOutcome>("change_apply", { commands, label: label ?? null, baseRevision: madeFrom ?? null }),
    /** Changes a schematic by what is meant. The app works out the details, such as wires that follow. */
    draft: (circuit: CircuitId, steps: CircuitStep[], label: string) =>
      call<ChangeOutcome>("change_draft", { circuit, steps, label }),
    /** Moves things on a board together, by the names that the picture gives them. */
    move: (board: BoardId, items: string[], motion: Motion, label: string) =>
      call<ChangeOutcome>("change_move", { board, items, motion, label }),
    /** Finds places for components, or for all that have none. This can take ten seconds. */
    arrange: (board: BoardId, components: ComponentId[] | null) =>
      call<Arranged>("change_arrange", { board, components }),
    preview: (part: PartId, commands: Command[]) => call<PartState>("change_preview", { part, commands }),
    undo: () => call<ChangeOutcome>("change_undo"),
    redo: () => call<ChangeOutcome>("change_redo"),
    /** The problem is meant that breaks this rule with exactly these items. */
    acceptProblem: (item: CheckedItem, rule: string, items: string[], note: string) =>
      call<ChangeOutcome>("change_accept_problem", { item, rule, items, note }),
    takeBackAccepted: (item: CheckedItem, rule: string, items: string[]) =>
      call<ChangeOutcome>("change_take_back_accepted", { item, rule, items }),
    cancelTransaction: () => call<null>("change_cancel_transaction"),
  },
  tools: {
    useOnBoard: (board: BoardId, tool: BoardTool) => call<BoardWork>("tool_use_on_board", { board, tool }),
    /** Draws or changes something in a sketch. `points` come first and in the same step, for the tool to go around. */
    useInSketch: (part: PartId, sketch: FeatureId, points: SketchEdit[], tool: SketchTool) =>
      call<Sketched>("tool_use_in_sketch", { part, sketch, points, tool }),
    /** Lets a sketch follow edges of the body, or all edges of a face. */
    takeEdges: (part: PartId, sketch: FeatureId, shapes: ShapeRef[], construction: boolean) =>
      call<TakenEdges>("tool_take_edges", { part, sketch, shapes, construction }),
    /** Puts another part in the place of these instances. Joints go over where it has a face or edge like the old one. */
    exchangePart: (assembly: AssemblyId, instances: InstanceId[], part: PartId) =>
      call<Exchanged>("tool_exchange_part", { assembly, instances, part }),
    /** Adds instances at more places like that of one, each with a joint like its own. */
    repeatInstance: (assembly: AssemblyId, repetition: Repetition) =>
      call<Repeated>("tool_repeat_instance", { assembly, repetition }),
    /** Makes a screw or what belongs to one, unless the project has the same one already. `length` is in millimetres. */
    addStandardPart: (kind: StandardKind, size: string, length: number | null) =>
      call<MadePart>("tool_add_standard_part", { kind, size, length }),
    /** Makes two parts around a board, and an assembly in which all three stand together. */
    makeCase: (board: BoardId, choices: CaseChoices) => call<MadeCase>("tool_make_case", { board, choices }),
    /** What the tool would do, without doing it. */
    previewInSketch: (part: PartId, sketch: FeatureId, tool: SketchTool) =>
      call<SketchPreview>("tool_preview_in_sketch", { part, sketch, tool }),
  },
  /** Drawings of other programs for a sketch. */
  dxf: {
    /** Asks for a file and reads it. `null` when the user cancels. */
    pick: () => call<PickedDxf | null>("dxf_pick"),
    /** What a picked file is when a length of 1 in it means this. */
    read: (path: string, unit: FlatFileUnit) => call<DxfDrawing>("dxf_read", { path, unit }),
    insert: (part: PartId, sketch: FeatureId, insertion: DxfInsertion) =>
      call<InsertedDxf>("dxf_insert", { part, sketch, insertion }),
  },
  query: {
    /** The app sends only what is new since the snapshot that the window has. */
    snapshot: async (known: Snapshot | null) => {
      const answer = await call<SnapshotUpdate>("query_snapshot", { known: known?.revision ?? null });
      return understand(() => toSnapshot(answer, known));
    },
    /** That of a board is its plate alone. */
    topology: (of: Member) => call<ShownTopology>("query_topology", { of }),
    /** Also lists what is closer than `gap` millimetres, unless that is 0. Can take up to a minute with a large board. */
    interference: (assembly: AssemblyId, gap: number) =>
      call<InterferenceReport>("query_interference", { assembly, gap }),
    /** How two faces, edges, parts or components lie to each other. */
    measure: (model: ModelRef, a: MeasuredThing, b: MeasuredThing) =>
      call<MeasuredPair>("query_measure", { model, a, b }),
    /** Of all parts that have a material. */
    weight: (model: ModelRef) => call<Weight>("query_weight", { model }),
    /** KiCad's footprints whose 3D shapes fit on these, the best first. */
    similarShapes: (footprints: FootprintId[]) =>
      call<Record<FootprintId, SimilarPart[]>>("query_similar_shapes", { footprints }),
    /** How high the 3D shape of such a footprint is. Its file has to be read for that. */
    similarHeight: (footprint: FootprintId, like: LibraryRef) =>
      call<number>("query_similar_height", { footprint, like }),
    /** The components on a board, or on those of an assembly, that have no 3D shape of their own. */
    boxedComponents: (model: ShownModel) => call<BoxedComponent[]>("query_boxed_components", { model }),
    billOfMaterials: (assembly: AssemblyId) => call<BomRow[]>("query_bill_of_materials", { assembly }),
    /**
     * What JLCPCB can solder on a board. One with errors is refused, unless its files are wanted `despiteProblems`.
     */
    jlcpcbKinds: (board: BoardId, despiteProblems: boolean) =>
      call<JlcpcbKind[]>("query_jlcpcb_kinds", { board, despiteProblems }),
    /** For every circuit and board of the project. */
    problemCounts: () => call<ProblemCounts[]>("query_problem_counts"),
    problems: (item: CheckedItem) => call<Problems>("query_problems", { item }),
    /** `exploded` also asks where the parts of an assembly go when it is pulled apart. */
    sceneChanges: async (model: ShownModel, known: Record<string, string>, exploded: boolean) => {
      const buffer = await call<ArrayBuffer>("scene_changes", { model, known, exploded });
      return understand(() => decodeSceneChanges(buffer));
    },
    /** What the flat renderer needs to get from the pieces it has, by their marks, to the page or board. */
    flatSceneChanges: async (request: SceneRequest, known: Record<string, string>) =>
      new Uint8Array(await call<ArrayBuffer>("flat_scene_changes", { request, known })),
    drawing: (drawing: DrawingId) => call<DrawingSheet>("drawing_render", { drawing }),
    /** Of pins, wires, pads, tracks and the like, by their names in the picture. `null` for one that has none. */
    nets: (request: SceneRequest, items: string[]) => call<Array<string | null>>("query_nets", { request, items }),
    /** What components would be called after renumbering them: all, or `only` some. Lists those that would change. */
    renumbered: (circuit: CircuitId, order: NumberOrder, only: ComponentId[] | null) =>
      call<NewReference[]>("query_renumbered", { circuit, order, only }),
    /** Everything that looks like a plug, in all circuits. */
    plugs: () => call<KnownPlug[]>("query_plugs"),
    /** What a cable between two plugs would connect. Reversed, the first pin of one meets the last pin of the other. */
    cable: (one: PlugName, other: PlugName, reversed: boolean) =>
      call<Cable>("query_cable", { one, other, reversed }),
    /** What has to be known of things on a board while they are moved. Refused when one of them is locked. */
    lifted: (board: BoardId, items: string[]) => call<Lifted>("query_lifted", { board, items }),
    /** What there is on a board in numbers. */
    boardFigures: (board: BoardId) => call<BoardFigures>("query_board_figures", { board }),
    /** Groups that are wired like these components. A tool can lay them out in the same way. */
    channels: (board: BoardId, components: string[]) => call<Channels>("query_channels", { board, components }),
    /** What a case around a board would be like. Can take up to a minute while 3D shapes are still read. */
    casePlan: (board: BoardId, choices: CaseChoices) => call<CasePlan>("query_case", { board, choices }),
    /** What a click with the track tool would lay. */
    track: (board: BoardId, request: TrackRequest) => call<TrackPreview>("query_track", { board, request }),
  },
  /** One job at a time. It goes on by itself, and `on.routing` tells about it after each round and at its end. */
  routing: {
    /** Answers as soon as the router works. Without `nets` it takes all that have open connections. */
    start: (board: BoardId, nets: NetName[] | null) => call<RoutingReport>("routing_start", { board, nets }),
    /** Answers when what was routed until then is on the board, whoever started the job. */
    stop: () => call<RoutingReport | null>("routing_stop"),
    /** The latest job, also when it is over. */
    report: () => call<RoutingReport | null>("routing_report"),
  },
  /** One runs at a time, others wait. `on.simulation` tells how far each has come, also those that agents start. */
  simulation: {
    start: (circuit: CircuitId, testSetup: TestSetupId) =>
      call<SimulationReport>("simulation_start", { circuit, testSetup }),
    stop: (job: JobId) => call<null>("simulation_stop", { job }),
    results: (circuit: CircuitId, testSetup: TestSetupId) =>
      call<SimulationResults>("simulation_results", { circuit, testSetup }),
    /** Everything that was recorded, if `of` is empty. At most so many points for each curve. */
    curves: (job: JobId, of: Recorded[], part: [from: number, to: number] | null, points: number) =>
      call<ShownCurves>("simulation_curves", { job, of, runs: [], part, points }),
    /**
     * Asks for a file and writes every point of these curves into it, or of all when `of` is empty. Resolves to where
     * it is, or to `null` when the user cancels.
     */
    exportCurves: (job: JobId, of: Recorded[], part: [from: number, to: number] | null) =>
      call<string | null>("simulation_export", { job, of, part }),
    /** How each component of the circuit is simulated as it is now. */
    parts: (circuit: CircuitId) => call<SimulatedPart[]>("simulation_parts", { circuit }),
    /** What to ask somebody who describes a part by its data sheet. */
    dataSheets: () => call<DataSheetKind[]>("simulation_data_sheets"),
    /** Asks for a file with simulation models. `null` when the user cancels. */
    openModels: () => call<PickedModels | null>("simulation_open_models"),
    /** Without `pins` their names have to say which of them belong together. */
    giveModel: (circuit: CircuitId, component: ComponentId, source: ModelSource, pins: StatedPins[] | null) =>
      call<GivenModel>("simulation_give_model", { circuit, components: [component], andAlike: false, source, pins }),
  },
  library: {
    search: (query: Query) => call<SearchPage>("library_search", { query }),
    item: (kind: PartKind, name: LibraryRef) => call<LibraryItem>("library_item", { kind, name }),
    /** A complete picture for the flat renderer, with the place where it is put at (0, 0). */
    scene: async (kind: PartKind, name: LibraryRef, unit: number, turn: Turn, mirrored: boolean) =>
      new Uint8Array(await call<ArrayBuffer>("library_scene", { kind, name, unit, turn, mirrored })),
    /** The same for a part as the project has it. */
    partScene: async (part: ProjectPart, unit: number) =>
      new Uint8Array(await call<ArrayBuffer>("library_part_scene", { part, unit })),
    /** Copies a part of the project into the user's own library, together with what belongs to it. */
    add: (part: ProjectPart, replace: boolean) => call<AddedParts>("library_add", { part, replace }),
    own: () => call<OwnLibrary>("library_own"),
    /** What components with this footprint would look like in 3D. */
    shape: (name: LibraryRef) => call<ShapeInSight>("library_shape", { name }),
  },
  exchange: {
    importStep: (part: PartId | null) => call<ChangeOutcome | null>("exchange_import_step", { part }),
    openKicad: () => call<OpenedKicad | null>("exchange_open_kicad"),
    /** Adds the symbols or the footprint of one file to the project. */
    importParts: () => call<ImportedParts | null>("exchange_import_parts"),
    /** Asks for a STEP file and puts its 3D shape on the footprint. */
    addShape: (footprint: FootprintId) => call<PlacedShape | null>("exchange_add_shape", { footprint }),
    /** Turns it by a quarter about an axis of the footprint. Without one it goes on to its next place. */
    turnShape: (footprint: FootprintId, index: number, about: Axis | null) =>
      call<PlacedShape>("exchange_turn_shape", { footprint, index, about }),
    /**
     * Lets the 3D shape of a similar footprint stand in. Without `like`, each gets that of one that differs only in the
     * pad below or its vias, if there is one.
     */
    useSimilar: (footprints: FootprintId[], like: LibraryRef | null) =>
      call<ChangeOutcome>("exchange_use_similar", { footprints, like }),
    /** Files to make a board with errors are refused, unless they are wanted `despiteProblems`. */
    exportTo: (target: ExportTarget, format: ExportFormat, despiteProblems = false) =>
      call<Exported | null>("exchange_export", { target, format, despiteProblems }),
    /** Writes a file or a folder for each of them into one folder. */
    exportAll: (items: ExportItem[], format: ExportFormat, despiteProblems = false) =>
      call<ExportedAll | null>("exchange_export_all", { items, format, despiteProblems }),
    /** Writes a flat face or a sketch at its true size, for a laser cutter. */
    exportCutting: (shape: FlatShape) => call<CuttingFile | null>("exchange_export_cutting", { shape }),
    /** Writes all of them into one file, for a 3D printer. */
    exportPrinting: (parts: PartId[]) => call<PrintingFile | null>("exchange_export_printing", { parts }),
  },
  settings: {
    get: () => call<Settings>("settings_get"),
    setTheme: (theme: Theme) => call<Settings>("settings_set_theme", { theme }),
    forgetProject: (folder: string) => call<Settings>("settings_forget_project", { folder }),
    chooseFolder: (kind: FolderKind) => call<Settings | null>("settings_choose_folder", { kind }),
    usualFolder: (kind: FolderKind) => call<Settings>("settings_usual_folder", { kind }),
  },
  agent: {
    status: () => call<AgentStatus>("agent_status"),
    setEnabled: (enabled: boolean) => call<AgentStatus>("agent_set_enabled", { enabled }),
    setPortEnabled: (enabled: boolean) => call<AgentStatus>("agent_set_port_enabled", { enabled }),
    setPortNumber: (number: number) => call<AgentStatus>("agent_set_port_number", { number }),
    renewKey: () => call<AgentStatus>("agent_renew_key"),
    /** To the question with this number. One that comes too late is ignored. */
    answer: (number: number, answer: WindowAnswer) => call<null>("agent_answer", { number, answer }),
  },
  window: {
    close: (discard: boolean) => call<null>("window_close", { discard }),
    /** Without it, the app asks about unsaved work in a dialog of its own. */
    isAsking: () => call<null>("window_is_asking"),
  },
  on: {
    session: (handle: (event: SessionEvent) => void) =>
      listen<SessionEvent>("session", ({ payload }) => handle(payload)),
    routing: (handle: (report: RoutingReport) => void) =>
      listen<RoutingReport>("routing", ({ payload }) => handle(payload)),
    simulation: (handle: (report: SimulationReport) => void) =>
      listen<SimulationReport>("simulation", ({ payload }) => handle(payload)),
    /** An agent wants to know what is shown here, or to show something. It does not wait for long. */
    agentAsks: (handle: (asked: AgentQuestion) => void) =>
      listen<AgentQuestion>("agent-asks", ({ payload }) => handle(payload)),
    /** By an agent. The window asks what is open now. */
    projectSwitched: (handle: () => void) => listen("project-switched", handle),
    closeRequested: (handle: () => void) => listen("close-requested", handle),
    /** The user has answered the app's own question and stays. */
    closeCancelled: (handle: () => void) => listen("close-cancelled", handle),
  },
};
