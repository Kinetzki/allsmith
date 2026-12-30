import { memo } from "react";

import type { RenderedPartsList } from "../../../shared/contract";
import { fitText } from "../model/fitText";
import { PaperText } from "./PaperText";

/** Between a text and the left side of its cell, as a share of the height of the cell. */
const PADDING = 0.3;

/** The table above the title block, with its texts as small and as short as they will be exported. */
export const PartsListShapes = memo(function PartsListShapes({ list }: { list: RenderedPartsList }) {
  return (
    <g className="dw-border dw-parts-list">
      {list.cells.map(({ at: [x, y], size: [width, height], text, text_height }, index) => {
        const fitted = fitText(text, text_height, width - 2 * PADDING * height);
        return (
          <g key={index}>
            <rect x={x} y={y} width={width} height={height} />
            <PaperText
              at={[x + PADDING * height, y + (height - text_height) / 2]}
              size={fitted.size}
              width={fitted.width}
            >
              {fitted.text}
            </PaperText>
          </g>
        );
      })}
    </g>
  );
});
