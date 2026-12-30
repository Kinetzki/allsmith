import type {
  Command,
  DimensionId,
  Drawing,
  InstanceId,
  ModelRef,
  NoteId,
  ViewDirection,
  ViewId,
} from "../../shared/contract";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { useStoreOfActive } from "../../shared/state/pane";
import { apply, session } from "../../shared/state/session";
import { createStore } from "../../shared/state/store";
import { deleteItem } from "./model/commands";
import type { RoundStyle } from "./model/dimensions";
import type { ViewEdge } from "./model/edges";
import type { NoteDraft } from "./model/notes";
import type { Cut } from "./model/sections";

export type DrawingTool =
  | { type: "select" }
  | { type: "base_view"; model: ModelRef | undefined; direction: ViewDirection; exploded: number }
  | { type: "projected_view"; parent: ViewId }
  /** `at` is missing until the cutting line is placed on the parent view. */
  | { type: "section_view"; parent: ViewId; cut: Omit<Cut, "at"> & { at: number | undefined } }
  | { type: "dimension"; view: ViewId | undefined; picks: ViewEdge[]; round: RoundStyle }
  /** Points to the picked edge, if there is one. */
  | { type: "note"; draft: NoteDraft; view: ViewId | undefined; picks: ViewEdge[] }
  /** Points a note to the next edge that is picked. */
  | { type: "leader"; note: NoteId };

export type SheetItem =
  | { type: "view"; id: ViewId }
  | { type: "dimension"; id: DimensionId }
  | { type: "note"; id: NoteId }
  /** The circle that points at this instance. Every view can have one. */
  | { type: "part_number"; id: InstanceId; view: ViewId };

export const isSameItem = (a: SheetItem | null | undefined, b: SheetItem): boolean =>
  a?.type === b.type && a.id === b.id && (a.type !== "part_number" || b.type !== "part_number" || a.view === b.view);

interface EditorState {
  tool: DrawingTool;
  selected: SheetItem | null;
  failure: Failure | null;
}

const INITIAL: EditorState = { tool: { type: "select" }, selected: null, failure: null };

export const editor = createStore<EditorState>(INITIAL);
export const useEditor = <S>(select: (state: EditorState) => S): S => useStoreOfActive(editor, INITIAL, select);

export const resetEditor = () => editor.set(INITIAL);
export const chooseTool = (tool: DrawingTool) => editor.set({ tool, failure: null });
export const selectItem = (selected: SheetItem | null) => editor.set({ selected });

/** Whether the user would lose something that they have begun, if another document was opened now. */
export const isInUse = () => editor.get().tool.type !== "select";
export const selectedItem = () => editor.get().selected;

/** Resolves to whether the session accepted the change. A refusal is shown in the panel. */
export async function commit(...commands: Command[]): Promise<boolean> {
  try {
    await apply(commands);
    editor.set({ failure: null });
    return true;
  } catch (cause) {
    editor.set({ failure: toFailure(cause) });
    return false;
  }
}

/** A second click that comes before the answer to the first would do the same thing again. */
const isWaiting = () => session.get().pending > 0;

type Addition = Extract<Command, { type: "add_view" | "add_dimension" | "add_note" | "edit_note" }>;

/** Does what the current tool was used for. Dimensions and marks often come in numbers, so those tools stay. */
export async function place(addition: Addition | undefined): Promise<void> {
  const { tool } = editor.get();
  if (!addition || isWaiting()) return;
  if (!(await commit(addition)) || editor.get().tool !== tool) return;
  if (tool.type === "dimension" || (tool.type === "note" && tool.draft.type === "surface")) {
    chooseTool({ ...tool, view: undefined, picks: [] });
    return;
  }
  chooseTool({ type: "select" });
  if (addition.type === "add_view") selectItem({ type: "view", id: addition.view.id });
  if (addition.type === "add_note") selectItem({ type: "note", id: addition.note.id });
}

/** Applies a form. */
export async function submit(command: Command): Promise<void> {
  if (!isWaiting()) await commit(command);
}

/** Deletes the selected item, once even when the key is held down. */
export async function remove(drawing: Drawing, item: SheetItem): Promise<void> {
  const command = deleteItem(drawing, item);
  if (!command || isWaiting()) return;
  if (await commit(command)) selectItem(null);
}
