import { emit } from "@tauri-apps/api/event";

import type {
  Actor,
  Arranged,
  AssemblyId,
  BoardId,
  BoardTool,
  BoardWork,
  CaseChoices,
  ChangedItem,
  ChangeOutcome,
  CheckedItem,
  CircuitStep,
  Command,
  ComponentId,
  Exchanged,
  ExportTarget,
  FeatureStatus,
  HistoryStep,
  InstanceId,
  LeftOutEdge,
  MadeCase,
  MadePart,
  Motion,
  Part,
  PartId,
  PartState,
  Problem,
  ProblemCounts,
  Problems,
  Project,
  ProjectInfo,
  Repeated,
  Repetition,
  SessionEvent,
  ShapeRef,
  SketchEdit,
  Sketched,
  SketchTool,
  Snapshot,
  StandardKind,
  TakenEdges,
  Warning,
} from "../shared/contract";
import { allItems } from "../shared/model/projectItems";
import { boardAt, partAt } from "../shared/model/members";
import { countsInWords } from "../shared/units/count";
import { suggestPlaces } from "./arranging";
import { obstaclesIn } from "./assemblyBodies";
import { BOARD_TOOL_LABELS, workedOut } from "./boardTools";
import { caseAround } from "./cases";
import { applyCommand } from "./commands";
import { draft } from "./drafting";
import { brokenJointsIn, exchange, repeat } from "./instances";
import { find } from "./lists";
import { changesNothing, moveOnBoard } from "./moving";
import { partStateOf } from "./partState";
import { countProblems, isError, listProblems } from "./problems";
import { refusal } from "./refusal";
import { refuseReserved } from "./reserving";
import { drawnWith, sketchIn, TOOL_LABELS } from "./sketchTools";
import { standardPart } from "./standardParts";
import { takeOver } from "./takingEdges";

interface Version {
  project: Project;
  step: HistoryStep;
}

/** So many errors are named when the files of a board are refused. */
const MOST_NAMED = 20;

const lacking = <T extends { id: string }>(items: T[], others: T[]): T[] =>
  items.filter(({ id }) => !others.some((other) => other.id === id));

/** Keeps documents and undo steps like the session does, and tells the window what happens to them. */
export class FakeSession {
  /** States that the stand-in cannot work out on its own. */
  readonly statuses = new Map<string, FeatureStatus>();
  /** What is wrong with a circuit or board, by its id. The stand-in checks nothing on its own. */
  problems = new Map<string, Problem[]>();
  /** What nobody has checked of a board, by its id and in the words of the app. */
  notJudged = new Map<string, string[]>();
  /** How many milliseconds the areas and the check of a board need after a change, or `null` to wait for `settle`. */
  settlingTime: number | null = 0;
  /** Footprints whose 3D shapes are still being read, until `loadShapes`. */
  readonly loading = new Set<string>();
  /** Changes a part's state the way the constraint solver would. */
  solve: (part: Part, state: PartState) => void = () => undefined;
  /** The board that nobody but the router can change for now. */
  reserved: BoardId | null = null;
  revision = 1;
  dirty = false;
  /** Whether unsaved work can be written down for recovery after a crash. */
  isProtecting = true;

  private undoSteps: Version[] = [];
  private redoSteps: Version[] = [];
  private readonly unsettled = new Set<string>();

  constructor(
    public project: Project,
    /** Nothing as long as no project is open. */
    public info: ProjectInfo | null,
  ) {}

  emit(event: SessionEvent): Promise<void> {
    return emit("session", event);
  }

  /** A change by anyone, as the session would commit it. */
  change(actor: Actor, commands: Command[], label = commands[0]?.type.replaceAll("_", " ") ?? "change"): ChangeOutcome {
    return this.changeWith(actor, label, (project) =>
      commands.flatMap((command) => applyCommand(project, structuredClone(command))),
    );
  }

  /** The same for a change of a circuit in the words of people. */
  draft(actor: Actor, circuit: string, steps: CircuitStep[], label: string): ChangeOutcome {
    return this.changeWith(actor, label, (project) => draft(project, circuit, structuredClone(steps)));
  }

  /** The same for things on a board. A move that goes nowhere is no change. */
  move(actor: Actor, board: string, items: string[], motion: Motion, label: string): ChangeOutcome {
    if (changesNothing(motion)) return this.unchanged();
    return this.changeWith(actor, label, (project) => moveOnBoard(project, board, items, motion));
  }

  /** The same for places that the app has found for components, or for all without one. */
  arrange(actor: Actor, id: BoardId, components: ComponentId[] | null): Arranged {
    const { placements, without_room } = suggestPlaces(this.project, find(this.project.boards, id), components);
    const edits = placements.map((placement) => ({ type: "place", placement }) as const);
    const outcome =
      edits.length > 0
        ? this.change(actor, [{ type: "edit_board", board: id, edits }], "Suggest placement")
        : this.unchanged();
    return { outcome, placed: edits.length, without_room };
  }

  /** The same for a tool of a board. */
  workOn(actor: Actor, id: BoardId, tool: BoardTool): BoardWork {
    const { edits, ...work } = workedOut(this.project, find(this.project.boards, id), tool);
    const outcome =
      edits.length > 0
        ? this.change(actor, [{ type: "edit_board", board: id, edits }], BOARD_TOOL_LABELS[tool.type])
        : this.unchanged();
    return { outcome, ...work };
  }

  /** The same for a tool of a sketch, after the points that it goes around. */
  drawWith(actor: Actor, part: string, sketch: string, points: SketchEdit[], tool: SketchTool): Sketched {
    const before = sketchIn(this.project, part, sketch);
    const outcome = this.changeWith(actor, TOOL_LABELS[tool.type], (project) => {
      applyCommand(project, { type: "edit_sketch", part, sketch, edits: structuredClone(points) });
      Object.assign(sketchIn(project, part, sketch), drawnWith(sketchIn(project, part, sketch), tool));
      return [{ type: "part", id: part }];
    });
    const after = sketchIn(this.project, part, sketch);
    return {
      outcome,
      made: lacking(after.entities, before.entities),
      rules: lacking(after.constraints, before.constraints),
      dropped: lacking(before.constraints, after.constraints),
    };
  }

  /** The same for edges of the body that a sketch is to follow. Here it does so only once. */
  takeEdges(actor: Actor, part: string, sketch: string, shapes: ShapeRef[], construction: boolean): TakenEdges {
    const before = sketchIn(this.project, part, sketch);
    let left_out: LeftOutEdge[] = [];
    const outcome = this.changeWith(actor, "Take edges", (project) => {
      left_out = takeOver(find(project.parts, part), sketch, shapes, construction);
      return [{ type: "part", id: part }];
    });
    return { outcome, made: lacking(sketchIn(this.project, part, sketch).entities, before.entities), left_out };
  }

  /** The same for another part in the place of instances. */
  exchangePart(actor: Actor, assembly: AssemblyId, instances: InstanceId[], part: PartId): Exchanged {
    let fate: Pick<Exchanged, "kept" | "lost"> = { kept: [], lost: [] };
    const outcome = this.changeWith(actor, "Exchange part", (project) => {
      fate = exchange(project, find(project.assemblies, assembly), instances, part, this.loading);
      return [{ type: "assembly", id: assembly }];
    });
    return { outcome, ...fate };
  }

  /** The same for more of one instance. */
  repeatInstance(actor: Actor, assembly: AssemblyId, repetition: Repetition): Repeated {
    let found: Pick<Repeated, "made" | "taken"> = { made: [], taken: [] };
    const outcome = this.changeWith(actor, "Repeat instance", (project) => {
      found = repeat(project, find(project.assemblies, assembly), repetition, this.loading);
      return [{ type: "assembly", id: assembly }];
    });
    return { outcome, ...found };
  }

  /** The same for a standard part. Here it is known again by its name alone. */
  addStandardPart(actor: Actor, kind: StandardKind, size: string, length: number | null): MadePart {
    const wanted = standardPart(kind, size, length);
    const same = this.project.parts.find(({ name }) => name === wanted.name);
    if (same) return { outcome: this.unchanged(), part: same.id, is_new: false };
    const outcome = this.changeWith(actor, "Add standard part", (project) => {
      project.parts.push(wanted);
      return [{ type: "part", id: wanted.id }];
    });
    return { outcome, part: wanted.id, is_new: true };
  }

  /** The same for a case around a board. */
  makeCase(actor: Actor, board: BoardId, choices: CaseChoices): MadeCase {
    const { box, lid, assembly, plan } = caseAround(this.project, find(this.project.boards, board), choices);
    const outcome = this.changeWith(actor, "Add case", (project) => {
      project.parts.push(box, lid);
      project.assemblies.push(assembly);
      return [{ type: "part", id: box.id }, { type: "part", id: lid.id }, { type: "assembly", id: assembly.id }];
    });
    return { outcome, case: box.id, lid: lid.id, assembly: assembly.id, plan };
  }

  private unchanged(): ChangeOutcome {
    return { revision: this.revision, changed: [], failures: [], skipped: [], warnings: this.warnings() };
  }

  /** The same for a change that the window has no command for. */
  changeWith(actor: Actor, label: string, change: (project: Project) => ChangedItem[]): ChangeOutcome {
    const project = structuredClone(this.project);
    const changed = change(project);
    refuseReserved(this.project, project, this.reserved);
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
        project.assemblies.map((assembly) => [
          assembly.id,
          {
            placements: Object.fromEntries(assembly.instances.map(({ id, placement }) => [id, placement])),
            broken_joints: brokenJointsIn(project, assembly, this.loading),
            missing_parts: assembly.instances
              .filter((instance) => !partAt(project, instance) && !boardAt(project, instance))
              .map(({ id }) => id),
            without_body: obstaclesIn(project, assembly),
          },
        ]),
      ),
      undo: this.undoSteps.at(-1)?.step ?? null,
      redo: this.redoSteps.at(-1)?.step ?? null,
    };
  }

  /** The areas and the check of a board have caught up with its last change. */
  settle(board: string): void {
    const isThere = this.project.boards.some(({ id }) => id === board);
    if (this.unsettled.delete(board) && isThere) void this.emit({ type: "settled", revision: this.revision, board });
  }

  /** The 3D shapes of all footprints are there, so that boards look different without having changed. */
  loadShapes(): Promise<void> {
    this.loading.clear();
    return this.emit({ type: "shapes_loaded", boards: this.project.boards.map(({ id }) => id) });
  }

  protected problemsOf(item: CheckedItem): Problems {
    const problems = listProblems(this.project, this.problems, item);
    return { is_settled: !this.unsettled.has(item.id), problems, not_judged: this.notJudged.get(item.id) ?? [] };
  }

  protected problemCounts(): ProblemCounts[] {
    const { circuits, boards } = this.project;
    const items: CheckedItem[] = [
      ...circuits.map(({ id }) => ({ type: "circuit", id }) as const),
      ...boards.map(({ id }) => ({ type: "board", id }) as const),
    ];
    return items.map((item) => {
      const { is_settled, problems } = this.problemsOf(item);
      return { item, is_settled, ...countProblems(problems) };
    });
  }

  /** Factory files need an outline in any case, and no errors unless the user wants them all the same. */
  protected checkCanBeMade({ type, id }: ExportTarget, despiteProblems: boolean): void {
    if (type !== "board") return;
    const { outline, circuit } = find(this.project.boards, id);
    if (outline.type === "none") throw refusal("NO_OUTLINE", "the board has no outline: nothing is drawn yet");
    const items: CheckedItem[] = [{ type, id }, ...(circuit ? [{ type: "circuit", id: circuit } as const] : [])];
    const errors = items.flatMap((item) => this.problemsOf(item).problems.filter(isError));
    if (errors.length === 0 || despiteProblems) return;
    const message = `the board and its schematic have ${countsInWords([[errors.length, "error"]])}`;
    throw refusal("BOARD_HAS_PROBLEMS", message, { total: errors.length, problems: errors.slice(0, MOST_NAMED) });
  }

  protected travel(direction: "Undo" | "Redo"): ChangeOutcome {
    this.refuseBeforeRecovery();
    const isUndo = direction === "Undo";
    const [from, to] = isUndo ? [this.undoSteps, this.redoSteps] : [this.redoSteps, this.undoSteps];
    const version = from.at(-1);
    if (!version) {
      throw refusal(isUndo ? "NOTHING_TO_UNDO" : "NOTHING_TO_REDO", `there is nothing to ${direction.toLowerCase()}`);
    }
    refuseReserved(this.project, version.project, this.reserved);
    from.pop();
    to.push({ project: this.project, step: version.step });
    return this.commit(version.project, "user", `${direction}: ${version.step.label}`, allItems(version.project));
  }

  protected restart(project: Project): void {
    Object.assign(this, { project, revision: this.revision + 1, dirty: false, undoSteps: [], redoSteps: [] });
    this.unsettled.clear();
  }

  protected refuseBeforeRecovery(): void {
    if (this.info?.recovery === "available") throw refusal("RECOVERY_PENDING", "the unsaved work comes first");
  }

  protected warnings(): Warning[] {
    return this.canProtect() ? [] : ["RECOVERY_UNAVAILABLE"];
  }

  protected stateOf(part: Part): PartState {
    const state = partStateOf(part, this.statuses);
    this.solve(part, state);
    return state;
  }

  private commit(project: Project, actor: Actor, label: string, changed: ChangedItem[]): ChangeOutcome {
    this.project = project;
    this.revision += 1;
    this.dirty = true;
    for (const item of changed) if (item.type === "board") this.unsettle(item.id);
    void this.emit({ type: "changed", revision: this.revision, actor, label, changed });
    return { revision: this.revision, changed, failures: [], skipped: [], warnings: this.warnings() };
  }

  private unsettle(board: string): void {
    this.unsettled.add(board);
    if (this.settlingTime !== null) setTimeout(() => this.settle(board), this.settlingTime);
  }

  private canProtect(): boolean {
    return this.isProtecting && this.info?.recovery !== "damaged";
  }
}
