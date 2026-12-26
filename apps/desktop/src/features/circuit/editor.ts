import { IDLE, lossNote, type Selecting, withoutLost } from "../../shared/flat/selecting";
import { clearItems } from "../../shared/state/itemSelection";
import { useStoreOfActive } from "../../shared/state/pane";
import { createStore } from "../../shared/state/store";
import type { JoinedNames } from "./model/joining";
import type { PlacingComponent } from "./tools/component";
import type { Naming } from "./tools/netName";
import type { Supplying } from "./tools/supply";
import type { Writing } from "./tools/text";
import { NO_WIRE, type Wiring } from "./tools/wire";

/** The open tool, and how far the user has come with it. */
export type CircuitTool =
  | { type: "select"; doing: Selecting }
  | { type: "place"; doing: PlacingComponent }
  | { type: "wire"; doing: Wiring }
  | { type: "net_name"; doing: Naming }
  | { type: "supply"; doing: Supplying }
  | { type: "text"; doing: Writing }
  | { type: "leave_open" };

/** The user has to say which name stays. Without an answer nothing changes. */
export interface JoinQuestion {
  names: JoinedNames;
  answer(kept: string | undefined): void;
}

interface EditorState {
  tool: CircuitTool;
  /** Why the last change was refused, or what became of something that was in the user's hands. */
  note: string | undefined;
  /** Two changes can be on their way at once. */
  questions: JoinQuestion[];
}

export const SELECT: CircuitTool = { type: "select", doing: IDLE };
const INITIAL: EditorState = { tool: SELECT, note: undefined, questions: [] };

export const editor = createStore<EditorState>(INITIAL);
export const useEditor = <S>(select: (state: EditorState) => S): S => useStoreOfActive(editor, INITIAL, select);

export const chooseTool = (tool: CircuitTool) => editor.set({ tool, note: undefined });

export function resetEditor(): void {
  const { questions } = editor.get();
  editor.set(INITIAL);
  for (const { answer } of questions) answer(undefined);
}

/** Whether the user would lose something that they have begun, if another document was opened now. */
export function isInUse(): boolean {
  const { tool, questions } = editor.get();
  return !(tool.type === "select" && tool.doing.type === "idle") || questions.length > 0;
}

/** Leaves the open tool, or the selection when none is open. */
export function stepBack(): void {
  if (editor.get().tool.type === "select") clearItems();
  else chooseTool(SELECT);
}

/** What was begun on a page ends with it. Something new goes on following the pointer on the next one. */
export function leavePage(): void {
  const { tool } = editor.get();
  if (tool.type === "select") chooseTool(SELECT);
  else if (tool.type === "wire") chooseTool({ type: "wire", doing: NO_WIRE });
  else editor.set({ note: undefined });
}

/** Lets go of what was deleted while the user was moving it, for example by an agent. */
export function letGoOfLost(has: (item: string) => boolean): void {
  const { tool } = editor.get();
  if (tool.type !== "select") return;
  const doing = withoutLost(tool.doing, has);
  if (doing === tool.doing) return;
  editor.set({ tool: { type: "select", doing }, note: lossNote(doing) });
}
