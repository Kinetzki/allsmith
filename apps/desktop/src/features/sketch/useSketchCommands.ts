import type { SketchEdit } from "../../shared/contract";
import { newId } from "../../shared/model/ids";
import { useRoutedBoard } from "../../shared/state/routing";
import { session, useSession } from "../../shared/state/session";
import { finishTask, workspace } from "../../shared/state/workspace";
import { allAccepted, commit, editor, openInput, type SketchRef, useEditor } from "./editor";
import { type ConstraintTool, constraintsFor, dimensionFor } from "./model/constraints";
import { NO_DRAFT } from "./model/drafting";
import { removeEntities } from "./model/removing";
import { useSketch } from "./useSketch";

/** What the toolbar, the panel and the keyboard can do with the current selection. */
export function useSketchCommands(target: SketchRef) {
  const open = useSketch(target);
  const selected = useEditor((state) => state.selected);
  const isWaiting = useSession((state) => state.pending > 0);
  const isLocked = useRoutedBoard({ type: "sketch", ...target }) !== undefined;
  const shapes = selected.flatMap((id) => open?.figure.byId.get(id) ?? []);
  const constraintIds = selected.filter((id) => open?.sketch.constraints.some((constraint) => constraint.id === id));
  const removal: SketchEdit[] = [
    ...constraintIds.map((constraint): SketchEdit => ({ type: "remove_constraint", constraint })),
    ...removeEntities(open?.sketch.entities ?? [], new Set(shapes.map(({ id }) => id))),
  ];

  const strays = open?.strays ?? [];
  const taken = shapes.filter((shape) => shape.type !== "point" && shape.isTaken).map(({ id }) => id);
  const released = strays.length > 0 ? strays : taken;

  /** A second press while the first is still on its way would do the same thing twice. */
  const change = async (edits: SketchEdit[], label: string): Promise<boolean> =>
    edits.length > 0 && session.get().pending === 0 && commit(target, edits, label);

  const constrain = (tool: ConstraintTool) =>
    change(
      constraintsFor(tool, shapes).map((rule) => ({ type: "add_constraint", constraint: { id: newId(), rule } })),
      "Add constraint",
    );

  const addDimension = () => {
    const rule = dimensionFor(shapes);
    if (rule) openInput({ rule });
  };

  const remove = async () => {
    if (!(await change(removal, "Delete from sketch"))) return;
    editor.set((state) => ({ selected: state.selected.filter((id) => !selected.includes(id)) }));
  };

  const toggleConstruction = async () => {
    const curves = shapes.filter((shape) => shape.type !== "point");
    if (curves.length === 0) return editor.set(({ construction }) => ({ construction: !construction }));
    const construction = curves.some((shape) => !shape.construction);
    const edits = curves.map(({ id }): SketchEdit => ({ type: "set_construction", entity: id, construction }));
    await change(edits, construction ? "Make construction geometry" : "Make profile geometry");
  };

  /** All curves whose edges are gone, or else the selected ones, become ordinary ones where they are. */
  const letGo = () => change(released.map((entity) => ({ type: "let_go", entity })), "Let go of edges");

  /** A refusal of what was drawn last can only be shown while the sketch is open. */
  const finish = async () => {
    const { task } = workspace.get();
    if (await allAccepted()) finishTask(task);
  };

  /** Escape steps back once: from an open form, to the shape being drawn, the tool, the selection, the model. */
  const stepBack = () => {
    const { draft, tool, selected, input, isMoving } = editor.get();
    if (input) editor.set({ input: null });
    else if (isMoving) editor.set({ isMoving: false });
    else if (draft.anchors.length > 0) editor.set({ draft: NO_DRAFT });
    else if (tool !== "select") editor.set({ tool: "select" });
    else if (selected.length > 0) editor.set({ selected: [] });
    else void finish();
  };

  return {
    open,
    shapes,
    isLocked,
    canConstrain: (tool: ConstraintTool) => !isLocked && !isWaiting && constraintsFor(tool, shapes).length > 0,
    canDimension: !isLocked && dimensionFor(shapes) !== undefined,
    canRemove: !isLocked && !isWaiting && removal.length > 0,
    canLetGo: !isLocked && !isWaiting && released.length > 0,
    constrain,
    addDimension,
    remove,
    letGo,
    toggleConstruction,
    finish,
    stepBack,
  };
}
