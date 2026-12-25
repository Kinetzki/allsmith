import type { Answer } from "../../shared/flat/tool";
import type { Vec2 } from "../../shared/geometry/vector";
import { change } from "./changes";
import { type BoardTool, editor, SELECT } from "./editor";
import { presentOutline } from "./followed";
import { withCutouts } from "./model/edge";
import type { OpenBoard } from "./model/open";

/** The board ends at the sides of this figure. What is cut out of it stays. */
export function closeEdge({ board }: OpenBoard, corners: Vec2[]): Answer {
  const { outline } = withCutouts([{ type: "polygon", points: corners }], corners, presentOutline(board));
  return handOver(SELECT, () => change(board.id, [{ type: "set_outline", outline }], "Draw the edge"));
}

/** Goes on with the next tool at once. When the change is refused, the user gets back what they had drawn. */
export function handOver(next: BoardTool, send: () => Answer): Answer {
  const { tool: before } = editor.get();
  editor.set({ tool: next });
  const answer = send();
  void answer.then((revision) => {
    if (revision === undefined && editor.get().tool === next) editor.set({ tool: before });
  });
  return answer;
}
