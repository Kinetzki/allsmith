import type {
  ConstraintRule,
  FeatureId,
  LeftOutEdge,
  PartId,
  PartState,
  ShapeRef,
  SketchConstraint,
  SketchEdit,
} from "../../shared/contract";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { useStoreOfActive } from "../../shared/state/pane";
import { apply, drawWithTool, session, takeEdges } from "../../shared/state/session";
import { createStore } from "../../shared/state/store";
import { workspace } from "../../shared/state/workspace";
import { conflictingConstraints } from "./model/conflicts";
import { type Draft, NO_DRAFT } from "./model/drafting";
import type { DrawingTool } from "./model/drawing";
import type { PointShape } from "./model/figure";
import type { ToolOptions, Wish, WishTool } from "./model/wishes";

export interface SketchRef {
  part: PartId;
  feature: FeatureId;
}

/** With "take_edges", clicks go to the model behind the sketch. */
export type SketchTool = "select" | "take_edges" | DrawingTool | WishTool;

/** A dimension whose number is being typed. `constraint` is missing while it is new. */
export interface DimensionInput {
  rule: ConstraintRule;
  constraint?: string;
  /** What its number follows. */
  formula?: string | undefined;
  /** What was typed before another direction was chosen. */
  typed?: string;
}

interface EditorState {
  tool: SketchTool;
  construction: boolean;
  /** Entities and constraints. */
  selected: string[];
  draft: Draft;
  /** What the user has told the tools besides places. */
  options: Partial<ToolOptions>;
  /** Constraints that had to go for the last use of a tool. */
  dropped: SketchConstraint[];
  /** Edges that could not be taken the last time. */
  leftOut: LeftOutEdge[];
  /** Drawn points that the session has not answered yet. The next shape can already share them. */
  sent: PointShape[];
  /** The solver's answer while something is dragged. */
  preview: PartState | null;
  input: DimensionInput | null;
  /** Whether the form for another plane is open. */
  isMoving: boolean;
  failure: Failure | null;
  /** Constraints that the refused change would contradict. */
  conflicts: string[];
}

const INITIAL: EditorState = {
  tool: "select",
  construction: false,
  selected: [],
  draft: NO_DRAFT,
  options: {},
  dropped: [],
  leftOut: [],
  sent: [],
  preview: null,
  input: null,
  isMoving: false,
  failure: null,
  conflicts: [],
};

export const editor = createStore<EditorState>(INITIAL);
export const useEditor = <S>(select: (state: EditorState) => S): S => useStoreOfActive(editor, INITIAL, select);

/** The form for another plane asks for shapes of the model as well, so it makes way. */
export const chooseTool = (tool: SketchTool) =>
  editor.set(({ isMoving }) => ({
    tool,
    draft: NO_DRAFT,
    input: null,
    dropped: [],
    leftOut: [],
    isMoving: isMoving && tool !== "take_edges",
  }));
export const openInput = (input: DimensionInput) => editor.set({ input, tool: "select", draft: NO_DRAFT });
export const togglePlaneForm = () =>
  editor.set(({ isMoving, tool }) => ({ isMoving: !isMoving, tool: tool === "take_edges" ? "select" : tool }));

export function toggleSelected(id: string, extend: boolean): void {
  editor.set(({ selected }) => {
    if (!extend) return { selected: [id] };
    return { selected: selected.includes(id) ? selected.filter((other) => other !== id) : [...selected, id] };
  });
}

let lastCommit: Promise<unknown> = Promise.resolve();

export function resetEditor(): void {
  lastCommit = Promise.resolve();
  editor.set(INITIAL);
}

/** Resolves to whether the session accepted the change. A refusal is shown in the panel. */
export const commit = (target: SketchRef, edits: SketchEdit[], label: string): Promise<boolean> =>
  send(target, async () => {
    await apply([{ type: "edit_sketch", part: target.part, sketch: target.feature, edits }], label);
    return true;
  }).then((isAccepted) => isAccepted === true);

/** Lets the app carry out a wish. What had to go for it is then named beside the tool. */
export async function carryOut(target: SketchRef, points: SketchEdit[], wish: Wish): Promise<void> {
  const done = await send(target, () => drawWithTool(target.part, target.feature, points, wish));
  if (done && isOpen(target.feature)) editor.set({ dropped: done.dropped });
}

/** Lets the sketch follow an edge of the body, or all edges of a face. */
export async function takeOver(target: SketchRef, shape: ShapeRef): Promise<void> {
  const { construction } = editor.get();
  editor.set({ leftOut: [] });
  const done = await send(target, () => takeEdges(target.part, target.feature, [shape], construction));
  if (done && isOpen(target.feature)) editor.set({ leftOut: done.left_out });
}

function send<T>(target: SketchRef, change: () => Promise<T>): Promise<T | undefined> {
  const answer = answered(target, change);
  lastCommit = answer;
  return answer;
}

async function answered<T>(target: SketchRef, change: () => Promise<T>): Promise<T | undefined> {
  const { failure: known } = editor.get();
  try {
    const answer = await change();
    // A change sent before this one may have been refused meanwhile, which the user still has to see.
    if (editor.get().failure === known) editor.set({ failure: null, conflicts: [] });
    return answer;
  } catch (cause) {
    showFailure(target, toFailure(cause));
    return undefined;
  }
}

/** Waits until every change is answered. Gives false when one was refused meanwhile, which the panel then shows. */
export async function allAccepted(): Promise<boolean> {
  const { failure } = editor.get();
  await lastCommit;
  const latest = editor.get().failure;
  return latest === null || latest === failure;
}

/** Sends a drawn shape. */
export function draw(target: SketchRef, edits: SketchEdit[], label: string): void {
  const points = edits.flatMap((edit): PointShape[] => {
    if (edit.type !== "add_entity") return [];
    const { id, construction, geometry } = edit.entity;
    if (geometry.type !== "point") return [];
    return [{ type: "point", id, at: geometry.at, isFree: true, isTaken: false, construction }];
  });
  editor.set(({ sent }) => ({ sent: [...sent, ...points] }));
  void commit(target, edits, label).finally(() =>
    editor.set(({ sent }) => ({ sent: sent.filter((point) => !points.includes(point)) })),
  );
}

function isOpen(feature: FeatureId): boolean {
  const { task } = workspace.get();
  return task.type === "sketch" && task.feature === feature;
}

export function showFailure({ part, feature }: SketchRef, failure: Failure): void {
  if (!isOpen(feature)) {
    console.error("A change of a closed sketch was refused", failure);
    return;
  }
  const kind = session
    .get()
    .snapshot?.project.parts.find(({ id }) => id === part)
    ?.features.find(({ id }) => id === feature)?.kind;
  const conflicts = kind?.type === "sketch" ? conflictingConstraints(failure, kind.sketch) : [];
  editor.set({ failure, conflicts, draft: NO_DRAFT });
}
