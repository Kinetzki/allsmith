import type { RenderedDimension } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { type PlacedText, textsOf } from "./dimensionText";
import { type Box, closedPathOf, pathOf } from "./geometry";
import { PaperText } from "./PaperText";

const ARROW_LENGTH = 3;
/** Around the texts, so that they are easy to hit. */
const REACH: Vec2 = [2, 1.75];

interface DimensionShapesProps {
  dimension: RenderedDimension;
  isSelected: boolean;
  /** How far the text is being dragged. */
  shift: Vec2;
}

export function DimensionShapes({ dimension, isSelected, shift }: DimensionShapesProps) {
  const { id, outcome, text_at } = dimension;
  const isDangling = outcome.type === "dangling";
  const texts = textsOf({ ...dimension, text_at: [text_at[0] + shift[0], text_at[1] + shift[1]] });
  return (
    <g
      className={`dw-dimension${isDangling ? " dw-dangling" : ""}${isSelected ? " dw-selected" : ""}`}
      data-dimension={id}
      role="img"
      aria-label={isDangling ? `Dimension without a value: ${outcome.reason}` : `Dimension ${outcome.text}`}
    >
      {isDangling && <title>{outcome.reason}</title>}
      {outcome.type === "value" && (
        <>
          <path className="dw-dimension-lines" d={pathOf(outcome.lines)} />
          <path className="dw-arrows" d={closedPathOf(outcome.arrows.map(arrowhead))} />
        </>
      )}
      <rect {...around(texts)} rx={1} />
      {texts.map(({ text, ...placed }, index) => (
        <PaperText key={index} {...placed}>
          {text}
        </PaperText>
      ))}
    </g>
  );
}

function around(texts: PlacedText[]): Box {
  const [left, bottom] = [0, 1].map((axis) => Math.min(...texts.map(({ at }) => at[axis] ?? 0))) as Vec2;
  const right = Math.max(...texts.map(({ at, width }) => at[0] + width));
  const top = Math.max(...texts.map(({ at, size }) => at[1] + size));
  const [x, y] = REACH;
  return { x: left - x, y: bottom - y, width: right - left + 2 * x, height: top - bottom + 2 * y };
}

function arrowhead([[x, y], [dx, dy]]: [Vec2, Vec2]): Vec2[] {
  const [backX, backY] = [x - dx * ARROW_LENGTH, y - dy * ARROW_LENGTH];
  const half = ARROW_LENGTH / 6;
  return [[x, y], [backX - dy * half, backY + dx * half], [backX + dy * half, backY - dx * half]];
}
