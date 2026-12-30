import type { ConstraintRule, FeatureId, PartId, PartState, SketchEdit } from "../../shared/contract";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { useStoreOfActive } from "../../shared/state/pane";
import { apply, session } from "../../shared/state/session";
import { createStore } from "../../shared/state/store";
import { workspace } from "../../shared/state/workspace";
import { conflictingConstraints } from "./model/conflicts";
import { type Draft, NO_DRAFT } from "./model/drafting";
import type { DrawingTool } from "./model/drawing";
import type { PointShape } from "./model/figure";

export interface SketchRef {
  part: PartId;
  feature: FeatureId;
}

export type SketchTool = "select" | DrawingTool;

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
  sent: [],
  preview: null,
  input: null,
  isMoving: false,
  failure: null,
  conflicts: [],
};

export const editor = createStore<EditorState>(INITIAL);
export const useEditor = <S>(select: (state: EditorState) => S): S => useStoreOfActive(editor, INITIAL, select);

export const chooseTool = (tool: SketchTool) => editor.set({ tool, draft: NO_DRAFT, input: null });
export const openInput = (input: DimensionInput) => editor.set({ input, tool: "select", draft: NO_DRAFT });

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
export function commit(target: SketchRef, edits: SketchEdit[], label: string): Promise<boolean> {
  const answer = send(target, edits, label);
  lastCommit = answer;
  return answer;
}

async function send({ part, feature }: SketchRef, edits: SketchEdit[], label: string): Promise<boolean> {
  const { failure: known } = editor.get();
  try {
    await apply([{ type: "edit_sketch", part, sketch: feature, edits }], label);
    // A change sent before this one may have been refused meanwhile, which the user still has to see.
    if (editor.get().failure === known) editor.set({ failure: null, conflicts: [] });
    return true;
  } catch (cause) {
    showFailure({ part, feature }, toFailure(cause));
    return false;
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
    return geometry.type === "point" ? [{ type: "point", id, at: geometry.at, isFree: true, construction }] : [];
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
