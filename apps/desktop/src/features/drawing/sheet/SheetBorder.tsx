import type { RenderedSheet } from "../../../shared/contract";
import { CELL_BASELINE, CELL_PADDING, sheetFrame } from "../model/sheets";
import { PaperText } from "./PaperText";
import { ProjectionSymbol } from "./ProjectionSymbol";

const LABEL_SIZE = 1.8;

export function SheetBorder({ sheet: rendered }: { sheet: RenderedSheet }) {
  const { sheet } = rendered;
  const { border, block, cells, shrink } = sheetFrame(rendered);
  const padding = CELL_PADDING * shrink;
  return (
    <g className="dw-border">
      <rect className="dw-paper" width={sheet.width} height={sheet.height} />
      <rect className="dw-frame" {...border} />
      {cells.map(({ x, y, width, height, label, value }) => (
        <g key={label}>
          <rect x={x} y={y} width={width} height={height} />
          <PaperText
            className="dw-label"
            at={[x + padding, y + height - padding - LABEL_SIZE * shrink]}
            size={LABEL_SIZE * shrink}
          >
            {label}
          </PaperText>
          <PaperText at={[x + padding, y + height * CELL_BASELINE]} size={value.size} width={value.width}>
            {value.text}
          </PaperText>
        </g>
      ))}
      <ProjectionSymbol at={[block.x + 161 * shrink, block.y + 18 * shrink]} size={shrink} angle={sheet.projection} />
      <rect className="dw-frame" {...block} />
    </g>
  );
}
