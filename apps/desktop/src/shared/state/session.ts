import type {
  AssemblyId,
  Axis,
  BoardId,
  BoardTool,
  CaseChoices,
  ChangedItem,
  ChangeOutcome,
  CheckedItem,
  CircuitId,
  CircuitStep,
  Command,
  ComponentId,
  DxfInsertion,
  FeatureId,
  FootprintId,
  InstanceId,
  LeftOut,
  LibraryRef,
  ModelSource,
  Motion,
  PartId,
  Problem,
  ProjectInfo,
  RecoveryAnswer,
  Repetition,
  SessionEvent,
  ShapeRef,
  SketchEdit,
  SketchTool,
  Snapshot,
  StandardKind,
} from "../contract";
import { backend, type StatedPins } from "../ipc/backend";
import { type Failure, toFailure } from "../ipc/failure";
import type { ProjectItem } from "../model/projectItems";
import { oneAtATime } from "./oneAtATime";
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
type ShapesListener = (boards: BoardId[]) => void;

const NO_PROJECT = { project: null, snapshot: null, agentRunning: null, agentChange: null };

export const session = createStore<SessionState>({ ...NO_PROJECT, epoch: 0, pending: 0 });

export const useSession = <S>(select: (state: SessionState) => S): S => useStore(session, select);
export const useProject = () => useSession((state) => state.snapshot?.project ?? null);
/** Whether a change of the user is still on its way. */
export const isChanging = (): boolean => session.get().pending > 0;

const changedListeners = new Set<ChangedListener>();

/**
 * Tells what was changed, by anyone, after the snapshot was refreshed, and in the order in which it happened. A board is
 * named once more when its copper areas and its check have caught up with the change.
 */
export function onChanged(listener: ChangedListener): () => void {
  changedListeners.add(listener);
  return () => changedListeners.delete(listener);
}

export const onItemChanged = (item: ProjectItem, listener: () => void): (() => void) =>
  onChanged((changed) => {
    if (changed.some((one) => one.type === item.type && one.id === item.id)) listener();
  });

let latestNews: Promise<unknown> = Promise.resolve();

/** A board can catch up while the window is still reading the change, so what came earlier is told first. */
function tellInOrder(changed: ChangedItem[], revision: number, whenRead?: Promise<void>): Promise<void> {
  const { epoch } = session.get();
  const earlier = latestNews.catch(() => undefined);
  const told = Promise.all([whenRead, earlier]).then(() => {
    // Another project begins with a state of its own, and with other revisions.
    if (session.get().epoch !== epoch) return;
    for (const listener of [...changedListeners]) listener(changed, revision);
  });
  latestNews = told;
  return told;
}

/**
 * Tells when another project is open than before, or none any more, so that nothing is kept that was about the one before.
 * It comes with the first snapshot. By then the views of the project before are gone and have told where they were left.
 */
export function onOtherProject(listener: () => void): void {
  let folder: string | undefined;
  session.subscribe(() => {
    const { project, snapshot } = session.get();
    if (project?.folder === folder || (project && !snapshot)) return;
    folder = project?.folder;
    listener();
  });
}

type RefusedListener = (failure: Failure) => void;

const refusedListeners = new Set<RefusedListener>();

/** Tells what the app said to a change of the user that it did not carry out. The one who sent it hears it as well. */
export function onRefused(listener: RefusedListener): () => void {
  refusedListeners.add(listener);
  return () => refusedListeners.delete(listener);
}

type LeftOutListener = (leftOut: LeftOut[]) => void;

const leftOutListeners = new Set<LeftOutListener>();

/** Tells which simulation models of the library cannot be used, so that a part of the user has come without one. */
export function onModelsLeftOut(listener: LeftOutListener): () => void {
  leftOutListeners.add(listener);
  return () => leftOutListeners.delete(listener);
}

const shapesListeners = new Set<ShapesListener>();

/** Tells when 3D shapes of components are ready, so that these boards look different in 3D now, also in assemblies. */
export function onShapesLoaded(listener: ShapesListener): () => void {
  shapesListeners.add(listener);
  return () => shapesListeners.delete(listener);
}

/** Fetches the current snapshot. */
const refresh = oneAtATime(async () => {
  const snapshot = await backend.query.snapshot(session.get().snapshot);
  if (session.get().project) session.set({ snapshot });
});

export async function enterProject(project: ProjectInfo): Promise<void> {
  session.set({ ...NO_PROJECT, project });
  await refresh();
  session.set((state) => ({ epoch: state.epoch + 1 }));
}

/** An agent can restore the work of an earlier run as well. */
async function lookForRecovery(): Promise<void> {
  if ((session.get().project?.recovery ?? "none") === "none") return;
  const now = await backend.project.current();
  const { project } = session.get();
  if (now && now.folder === project?.folder && now.recovery !== project.recovery) session.set({ project: now });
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
async function userChange<T>(change: () => Promise<T>): Promise<T> {
  session.set((state) => ({ pending: state.pending + 1 }));
  try {
    return await seenThrough(change);
  } finally {
    session.set((state) => ({ pending: state.pending - 1 }));
  }
}

async function seenThrough<T>(change: () => Promise<T>): Promise<T> {
  try {
    const outcome = await change();
    await refresh();
    return outcome;
  } catch (cause) {
    const failure = toFailure(cause);
    for (const listener of [...refusedListeners]) listener(failure);
    throw failure;
  }
}

let latestChange: Promise<unknown> = Promise.resolve();

/**
 * Sends the user's changes in the order they were asked for, so that undo takes back the last one
 * and saving includes it.
 */
export function inTurn<T>(change: () => Promise<T>): Promise<T> {
  const answer = latestChange.then(change, change);
  latestChange = answer;
  return answer;
}

/** Asks something about the project as all changes before have left it. By then the window shows them as well. */
export const askAboutLatest = <T>(ask: () => Promise<T>): Promise<T> =>
  inTurn(async () => {
    await refresh();
    return ask();
  });

type Accepted = (outcome: ChangeOutcome) => void;

/** `onAccepted` hears of the outcome at once, and the caller only when the window shows it. */
const change = (ask: () => Promise<ChangeOutcome>, onAccepted?: Accepted) =>
  userChange(() =>
    inTurn(async () => {
      const outcome = await ask();
      onAccepted?.(outcome);
      const { left_out = [] } = outcome;
      if (left_out.length > 0) for (const listener of [...leftOutListeners]) listener(left_out);
      return outcome;
    }),
  );

export const apply = (commands: Command[], label?: string, onAccepted?: Accepted) =>
  change(() => backend.change.apply(commands, label), onAccepted);

/** So often in a row somebody else can be quicker before the user hears of it. */
const MOST_ATTEMPTS = 10;

/**
 * Sends a command, or several as one step, made from the project as all changes before have left it. If somebody else
 * has changed it by the time they arrive, such as an agent whose script had to end first, they are made once more. What
 * they replace as a whole would otherwise take that work back. Without a command nothing is sent.
 */
export const applyToLatest = (make: () => Command | Command[] | undefined, label: string): Promise<void> =>
  userChange(() =>
    inTurn(async () => {
      for (let attempt = 1; ; attempt += 1) {
        await refresh();
        const madeFrom = session.get().snapshot?.revision;
        const commands = [make() ?? []].flat();
        if (commands.length === 0) return;
        try {
          return void (await backend.change.apply(commands, label, madeFrom));
        } catch (cause) {
          if (toFailure(cause).code !== "STALE_REVISION" || attempt === MOST_ATTEMPTS) throw cause;
        }
      }
    }),
  );

export const changeDraft = (circuit: CircuitId, steps: CircuitStep[], label: string, onAccepted?: Accepted) =>
  change(() => backend.change.draft(circuit, steps, label), onAccepted);
export const moveOnBoard = (board: BoardId, items: string[], motion: Motion, label: string, onAccepted?: Accepted) =>
  change(() => backend.change.move(board, items, motion, label), onAccepted);
/** Finds places for components, or for all that have none. */
export const arrange = (board: BoardId, components: ComponentId[] | null) =>
  userChange(() => inTurn(() => backend.change.arrange(board, components)));
export const workOnBoard = (board: BoardId, tool: BoardTool) =>
  userChange(() => inTurn(() => backend.tools.useOnBoard(board, tool)));
/** Uses a tool in a sketch, after `points` for it to go around. */
export const drawWithTool = (part: PartId, sketch: FeatureId, points: SketchEdit[], tool: SketchTool) =>
  userChange(() => inTurn(() => backend.tools.useInSketch(part, sketch, points, tool)));
/** Lets a sketch follow edges of the body, or all edges of a face. */
export const takeEdges = (part: PartId, sketch: FeatureId, shapes: ShapeRef[], construction: boolean) =>
  userChange(() => inTurn(() => backend.tools.takeEdges(part, sketch, shapes, construction)));
/** Draws what another program has saved as DXF. */
export const insertDxf = (part: PartId, sketch: FeatureId, insertion: DxfInsertion) =>
  userChange(() => inTurn(() => backend.dxf.insert(part, sketch, insertion)));
/** Puts another part in the place of these instances. */
export const exchangePart = (assembly: AssemblyId, instances: InstanceId[], part: PartId) =>
  userChange(() => inTurn(() => backend.tools.exchangePart(assembly, instances, part)));
/** Adds instances at more places like that of one. */
export const repeatInstance = (assembly: AssemblyId, repetition: Repetition) =>
  userChange(() => inTurn(() => backend.tools.repeatInstance(assembly, repetition)));
/** Adds a screw or what belongs to one, or finds the same one in the project. */
export const addStandardPart = (kind: StandardKind, size: string, length: number | null) =>
  userChange(() => inTurn(() => backend.tools.addStandardPart(kind, size, length)));
/** Adds a case around a board, its lid, and an assembly with all three. */
export const makeCase = (board: BoardId, choices: CaseChoices) =>
  userChange(() => inTurn(() => backend.tools.makeCase(board, choices)));
/** Without `pins` their names have to say which of them belong together. */
export const giveSimulationModel = (
  circuit: CircuitId,
  component: ComponentId,
  source: ModelSource,
  pins: StatedPins[] | null,
) => userChange(() => inTurn(() => backend.simulation.giveModel(circuit, component, source, pins)));
export const undo = () => change(backend.change.undo);
export const redo = () => change(backend.change.redo);
export const acceptProblem = (item: CheckedItem, { rule, items }: Problem, note: string) =>
  userChange(() => inTurn(() => backend.change.acceptProblem(item, rule, items, note)));
export const takeBackAccepted = (item: CheckedItem, { rule, items }: Problem) =>
  userChange(() => inTurn(() => backend.change.takeBackAccepted(item, rule, items)));
/** Asks for the file. Without a part the geometry becomes a new one. */
export const importStep = (part: PartId | null) => userChange(() => backend.exchange.importStep(part));
/** Asks for the project and adds what it has to this one. */
export const openKicad = () => userChange(backend.exchange.openKicad);
/** Asks for a file with symbols or a footprint and adds them to the project. */
export const importParts = () => userChange(backend.exchange.importParts);
/**
 * Asks for a STEP file and puts its 3D shape on a footprint. A large one takes a while to read, and until then the
 * project is not being changed, so that nothing else has to wait.
 */
export const addShape = (footprint: FootprintId) => seenThrough(() => backend.exchange.addShape(footprint));
/**
 * Lets KiCad's 3D shape of `like` stand in, or without it the shapes of footprints that differ only in the pad below.
 * Their files are read first, and until then the project is not being changed.
 */
export const takeSimilarShapes = (footprints: FootprintId[], like: LibraryRef | null) =>
  seenThrough(() => backend.exchange.useSimilar(footprints, like));
/** Sets a 3D shape down again after a quarter turn about an axis of its footprint, or without one at its next place. */
export const turnShape = (footprint: FootprintId, index: number, about: Axis | null) =>
  userChange(() => inTurn(() => backend.exchange.turnShape(footprint, index, about)));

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
      await tellInOrder(event.changed, event.revision, refresh().then(lookForRecovery));
      return;
    case "settled":
      await tellInOrder([{ type: "board", id: event.board }], event.revision);
      return;
    case "shapes_loaded":
      for (const listener of [...shapesListeners]) listener(event.boards);
  }
}
