import type { RenderedDimension } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { cornersOf, textsOf } from "./dimensionText";
import { arrowhead, closedPathOf, pathOf, surround } from "./geometry";
import { PaperText } from "./PaperText";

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
      <rect {...surround(texts.flatMap(cornersOf), REACH)} rx={1} />
      {texts.map(({ text, ...placed }, index) => (
        <PaperText key={index} {...placed}>
          {text}
        </PaperText>
      ))}
    </g>
  );
}
