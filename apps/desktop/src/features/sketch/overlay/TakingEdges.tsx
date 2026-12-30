import { useEffect, useId } from "react";

import type { LeftOutEdge, ShapeRef } from "../../../shared/contract";
import { OVER_PICTURE } from "../../../shared/renderer/overPicture";
import { isSameRef, requestPicks, stopPicks } from "../../../shared/state/selection";
import { type SketchRef, takeOver, useEditor } from "../editor";

/** In milliseconds. The second click of a double click would ask for the same edges again. */
const DOUBLE_CLICK = 500;

/** As long as the tool is chosen, clicks go to the model behind the sketch. */
export function TakingEdges({ part, feature }: SketchRef) {
  const owner = useId();
  const leftOut = useEditor((state) => state.leftOut);
  useEffect(() => {
    let last: { shape: ShapeRef; at: number } | undefined;
    requestPicks({
      owner,
      accepts: ["edge", "face"],
      prompt: "Pick an edge, or a face for all its edges",
      chosen: [],
      onPick: ({ info: { reference: shape } }) => {
        const at = performance.now();
        const isRepeated = last !== undefined && at - last.at < DOUBLE_CLICK && isSameRef(last.shape, shape);
        last = { shape, at };
        if (!isRepeated) void takeOver({ part, feature }, shape);
      },
    });
    return () => stopPicks(owner);
  }, [owner, part, feature]);

  if (leftOut.length === 0) return null;
  return (
    <div className="cv-options sk-options" role="status" {...OVER_PICTURE}>
      <strong>Left out</strong>
      {inWords(leftOut).map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  );
}

/** One line for each reason. */
function inWords(edges: LeftOutEdge[]): string[] {
  const counts = new Map<string, number>();
  for (const { reason } of edges) counts.set(reason, (counts.get(reason) ?? 0) + 1);
  return [...counts].map(([reason, count]) =>
    count === 1 ? `1 edge that ${reason}.` : `${count} edges, each of which ${reason}.`,
  );
}
