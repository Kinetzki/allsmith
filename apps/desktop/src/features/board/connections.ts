import type { BoardView } from "../../shared/contract";
import type { FlatTool } from "../../shared/flat/tool";
import { type BoardTool, editor, useEditor } from "./editor";

/**
 * Lines to where something lay before would mislead. The picture leaves them out from the moment when it is picked
 * up until the app has moved it, and the tool draws those that lead to it.
 */
export function useConnectionsInSight(view: BoardView): BoardView {
  const isMoving = useEditor(({ tool, moves }) => moves > 0 || isInHand(tool));
  return isMoving ? { ...view, open_connections: false } : view;
}

const isInHand = (tool: BoardTool): boolean =>
  tool.type === "select" &&
  (tool.doing.type === "carrying" || (tool.doing.type === "reaching" && tool.doing.inPlace === undefined));

/** Notes for how long a dropped thing is on its way. */
export function withMovesNoted(tool: FlatTool): FlatTool {
  const noted =
    <P extends unknown[], R>(drop: ((...at: P) => R) | undefined) =>
    drop && ((...at: P): R => {
      const answer = drop(...at);
      if (answer instanceof Promise) waitFor(answer);
      return answer;
    });
  return { ...tool, press: noted(tool.press), drop: noted(tool.drop) };
}

function waitFor(answer: Promise<unknown>): void {
  editor.set(({ moves }) => ({ moves: moves + 1 }));
  void answer.finally(() => editor.set(({ moves }) => ({ moves: moves - 1 })));
}
