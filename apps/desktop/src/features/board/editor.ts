import { IDLE, lossNote, withoutLost } from "../../shared/flat/selecting";
import { clearItems } from "../../shared/state/itemSelection";
import { useStoreOfActive } from "../../shared/state/pane";
import { createStore } from "../../shared/state/store";
import type { Suggested } from "./placement/suggest";
import type { DrawingArea } from "./tools/area";
import { type Corners, noCorners } from "./tools/corners";
import type { Drawing } from "./tools/draw";
import type { PlacingFootprint } from "./tools/footprint";
import type { SelectingOnBoard } from "./tools/select";
import type { Writing } from "./tools/text";
import { type Tracking, withoutLostPieces } from "./tools/track";
import type { PlacingVia } from "./tools/via";

/** The open tool, and how far the user has come with it. */
export type BoardTool =
  | { type: "select"; doing: SelectingOnBoard }
  | { type: "track"; doing: Tracking }
  | { type: "via"; doing: PlacingVia }
  | { type: "area"; doing: DrawingArea }
  | { type: "footprint"; doing: PlacingFootprint }
  | { type: "text"; doing: Writing }
  | { type: "draw"; doing: Drawing }
  | { type: "edge"; doing: Corners };

/** What the settings of a board are about, one tab for each. */
export type SettingsTab = "edge" | "layers" | "rules" | "openings";

interface EditorState {
  tool: BoardTool;
  /** Why the last change was refused, or what became of something that was in the user's hands. */
  note: string | undefined;
  /** How many moves the app has not answered yet. */
  moves: number;
  /** The open tab of the settings, as long as they are open. */
  settings: SettingsTab | undefined;
  /** Whether the user is saying what the router is to do. */
  isPreparingRoute: boolean;
  /** Whether the app is looking for places of components. */
  isPlacing: boolean;
  suggested: Suggested | undefined;
}

export const SELECT: BoardTool = { type: "select", doing: IDLE };
const INITIAL: EditorState = {
  tool: SELECT,
  note: undefined,
  moves: 0,
  settings: undefined,
  isPreparingRoute: false,
  isPlacing: false,
  suggested: undefined,
};

export const editor = createStore<EditorState>(INITIAL);
export const useEditor = <S>(select: (state: EditorState) => S): S => useStoreOfActive(editor, INITIAL, select);

export const chooseTool = (tool: BoardTool) => editor.set({ tool, note: undefined });

/** What was begun on a board ends with it. What is still on its way to the app is answered all the same. */
export const resetEditor = () =>
  editor.set({ tool: SELECT, note: undefined, settings: undefined, isPreparingRoute: false, suggested: undefined });

export const openSettings = (settings: SettingsTab | undefined) => editor.set({ settings });

/** The edge is drawn on the board itself, so that the settings make way for it. */
export const drawEdge = () => {
  chooseTool({ type: "edge", doing: noCorners() });
  openSettings(undefined);
};

/** Whether the user would lose something that they have begun, if another document was opened now. */
export function isInUse(): boolean {
  const { tool, settings, isPreparingRoute, isPlacing } = editor.get();
  return !(tool.type === "select" && tool.doing.type === "idle") || settings !== undefined || isPreparingRoute || isPlacing;
}

/** Leaves the open tool, or the selection when none is open. */
export function stepBack(): void {
  if (editor.get().tool.type === "select") clearItems();
  else chooseTool(SELECT);
}

/**
 * Lets go of what was deleted while the user was moving it, for example by an agent, and of pieces of a track that are
 * gone. `revision` is that of the project which is asked.
 */
export function letGoOfLost(has: (item: string) => boolean, revision: number): void {
  const { tool } = editor.get();
  if (tool.type === "track") {
    const doing = withoutLostPieces(tool.doing, has, revision);
    if (doing !== tool.doing) editor.set({ tool: { type: "track", doing } });
  }
  if (tool.type !== "select") return;
  const { doing } = tool;
  if (doing.type === "reaching" || doing.type === "reshaping") {
    const items = doing.type === "reaching" ? doing.items : [doing.item];
    if (!items.every(has)) editor.set({ tool: SELECT, note: lossNote(IDLE) });
    return;
  }
  const left = withoutLost(doing, has);
  if (left !== doing) editor.set({ tool: { type: "select", doing: left }, note: lossNote(left) });
}
