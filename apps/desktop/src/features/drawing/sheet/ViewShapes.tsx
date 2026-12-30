import { memo } from "react";

import type { RenderedView } from "../../../shared/contract";
import { CuttingLineShapes } from "./CuttingLineShapes";
import { type Box, closedPathOf, lowestOf, pathOf } from "./geometry";
import { PaperText } from "./PaperText";

const CAPTION_SIZE = 3.5;
const CAPTION_GAP = 5;

/** A view can have many thousands of lines, too many to write down again for every step of the pointer. */
export const ViewShapes = memo(function ViewShapes({ view, box }: { view: RenderedView; box: Box }) {
  const { outcome, name, position } = view;
  if (outcome.type === "failed") {
    return (
      <g className="dw-failed">
        <rect {...box} />
        <foreignObject width={box.width} height={box.height} transform={`translate(${box.x} ${box.y + box.height}) scale(1 -1)`}>
          <p>
            {name}: {outcome.reason}
          </p>
        </foreignObject>
      </g>
    );
  }
  return (
    <g className="dw-view">
      <path className="dw-hatch" d={pathOf(outcome.hatch)} />
      <path className="dw-hidden" d={pathOf(outcome.hidden)} />
      <path className="dw-smooth" d={pathOf(outcome.smooth)} />
      <path className="dw-visible" d={closedPathOf(outcome.cut_faces.flat())} />
      <path className="dw-visible" d={pathOf(outcome.visible)} />
      {outcome.cutting_lines.map((cut) => (
        <CuttingLineShapes key={cut.section} cut={cut} />
      ))}
      <PaperText className="dw-caption" at={[position[0], lowestOf(outcome) - CAPTION_GAP - CAPTION_SIZE]} size={CAPTION_SIZE} anchor="middle">
        {name}
      </PaperText>
    </g>
  );
});
