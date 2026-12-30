import type { BoardId } from "../../../shared/contract";
import { isRouting } from "../../../shared/model/routing";
import { dismissRouting, routing, useRouting } from "../../../shared/state/routing";
import { chooseTool, editor, SELECT, useEditor } from "../editor";

/** What there is to say about the router over a board: what it is to do, how far it is, or what it has done. */
export type RouterStage = "preparing" | "working" | "over";

/** Nothing when the open tool needs the place, or when there is nothing to say. */
export function useRouterStage(board: BoardId): RouterStage | undefined {
  const { report, isWitnessed } = useRouting((state) => state);
  const isSelecting = useEditor(({ tool }) => tool.type === "select");
  const isPreparing = useEditor(({ isPreparingRoute }) => isPreparingRoute);
  if (report?.board === board && isRouting(report)) return "working";
  if (!isSelecting) return undefined;
  if (isPreparing) return "preparing";
  return report?.board === board && isWitnessed ? "over" : undefined;
}

/** Opens the panel in which the user says what to route. */
export function prepareRoute(): void {
  if (!isRouting(routing.get().report)) dismissRouting();
  chooseTool(SELECT);
  editor.set({ isPreparingRoute: true, suggested: undefined, form: undefined, work: undefined });
}

export const closeRoute = () => editor.set({ isPreparingRoute: false });
