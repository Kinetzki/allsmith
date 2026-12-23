import type { RenderedDimension } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { closedPathOf, pathOf } from "./geometry";
import { PaperText } from "./PaperText";

const TEXT_SIZE = 3.5;
const ARROW_LENGTH = 3;

interface DimensionShapesProps {
  dimension: RenderedDimension;
  isSelected: boolean;
  /** How far the text is being dragged. */
  shift: Vec2;
}

export function DimensionShapes({ dimension: { id, outcome, text_at }, isSelected, shift }: DimensionShapesProps) {
  const isDangling = outcome.type === "dangling";
  const text = isDangling ? "?" : outcome.text;
  const at: Vec2 = [text_at[0] + shift[0], text_at[1] + shift[1]];
  const half = (text.length * TEXT_SIZE) / 2.4 + 2;
  return (
    <g
      className={`dw-dimension${isDangling ? " dw-dangling" : ""}${isSelected ? " dw-selected" : ""}`}
      data-dimension={id}
      role="img"
      aria-label={isDangling ? `Dimension without a value: ${outcome.reason}` : `Dimension ${text}`}
    >
      {isDangling && <title>{outcome.reason}</title>}
      {outcome.type === "value" && (
        <>
          <path className="dw-dimension-lines" d={pathOf(outcome.lines)} />
          <path className="dw-arrows" d={closedPathOf(outcome.arrows.map(arrowhead))} />
        </>
      )}
      <rect x={at[0] - half} y={at[1] - TEXT_SIZE} width={2 * half} height={2 * TEXT_SIZE} rx={1} />
      <PaperText at={[at[0], at[1] - TEXT_SIZE / 2]} size={TEXT_SIZE} anchor="middle">
        {text}
      </PaperText>
    </g>
  );
}

function arrowhead([[x, y], [dx, dy]]: [Vec2, Vec2]): Vec2[] {
  const [backX, backY] = [x - dx * ARROW_LENGTH, y - dy * ARROW_LENGTH];
  const half = ARROW_LENGTH / 6;
  return [[x, y], [backX - dy * half, backY + dx * half], [backX + dy * half, backY - dx * half]];
}
