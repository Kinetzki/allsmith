import { Icon } from "../shared/icons/Icon";
import { stopRouting, useRoutedBoard, useRouting } from "../shared/state/routing";
import { useDocument, useTask } from "../shared/state/workspace";
import { Button } from "../shared/ui";
import { attempt } from "./shell";

/** Says why the open circuit or sketch cannot be changed while the router works on their board. */
export function RouterBanner() {
  const document = useDocument();
  const task = useTask();
  const isStopping = useRouting((state) => state.isStopping);
  const isSketch = document?.type === "part" && task.type === "sketch";
  const sketch = isSketch ? ({ type: "sketch", part: document.id, feature: task.feature } as const) : undefined;
  const board = useRoutedBoard(document?.type === "circuit" ? { type: "circuit", id: document.id } : sketch);
  if (!board) return null;
  return (
    <div className="ap-agent" role="status">
      <Icon name="route" />
      <p>
        The router is working on <strong>{board.name}</strong>. Until it is done,{" "}
        {isSketch ? "the sketch of its edge" : "its circuit"} cannot be changed.
      </p>
      <Button disabled={isStopping} onClick={() => void attempt(stopRouting)}>
        {isStopping ? "Stopping…" : "Stop"}
      </Button>
    </div>
  );
}
