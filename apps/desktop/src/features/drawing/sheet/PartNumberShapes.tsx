import type { PartNumber } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { DOT_RADIUS, NUMBER_RADIUS, pathOf } from "./geometry";
import { PaperText } from "./PaperText";

interface PartNumberShapesProps {
  part: PartNumber;
  isSelected: boolean;
  /** How far the circle is being dragged. */
  shift: Vec2;
}

export function PartNumberShapes({ part, isSelected, shift }: PartNumberShapesProps) {
  const { number, name, instance, text_height } = part;
  const at: Vec2 = [part.at[0] + shift[0], part.at[1] + shift[1]];
  const spot = part.leader?.[1];
  return (
    <g
      className={isSelected ? "dw-part-number dw-selected" : "dw-part-number"}
      data-part-number={instance}
      role="img"
      aria-label={`Part number ${number}: ${name}`}
    >
      <title>{name}</title>
      {spot && (
        <>
          <path className="dw-dimension-lines" d={pathOf([[rimToward(spot, at), spot]])} />
          <circle className="dw-arrows" cx={spot[0]} cy={spot[1]} r={DOT_RADIUS} />
        </>
      )}
      <circle className="dw-number-circle" cx={at[0]} cy={at[1]} r={NUMBER_RADIUS} />
      <PaperText at={[at[0], at[1] - text_height / 2]} size={text_height} anchor="middle">
        {String(number)}
      </PaperText>
    </g>
  );
}

/** Where a leader begins. Inside of the circle there is none to be seen. */
function rimToward(spot: Vec2, at: Vec2): Vec2 {
  const share = Math.min(1, NUMBER_RADIUS / distance2(at, spot));
  return [at[0] + (spot[0] - at[0]) * share, at[1] + (spot[1] - at[1]) * share];
}
