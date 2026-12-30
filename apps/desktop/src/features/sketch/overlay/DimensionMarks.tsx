import type { ConstraintRule, DisplayUnits, Sketch } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { formatAngle } from "../../../shared/units/angle";
import { formatLength } from "../../../shared/units/length";
import { openInput, toggleSelected } from "../editor";
import { followed, RULE_LABELS, ruleValue } from "../model/constraints";
import { layoutDimension } from "../model/dimensions";
import type { Figure } from "../model/figure";
import type { SketchView } from "../model/view";

const SIGNS: Partial<Record<ConstraintRule["type"], string>> = { radius: "R", diameter: "⌀" };

interface DimensionMarksProps {
  sketch: Sketch;
  figure: Figure;
  view: SketchView;
  centre: Vec2;
  units: DisplayUnits;
  selected: string[];
  conflicts: string[];
  /** Whether the numbers can only be read. */
  isLocked: boolean;
}

/** Dimensions with their numbers. A click selects one, a double click or Enter edits it. */
export function DimensionMarks(props: DimensionMarksProps) {
  const { sketch, figure, view, centre, units, selected, conflicts, isLocked } = props;
  return sketch.constraints.map(({ id, rule, formula }) => {
    const value = ruleValue(rule);
    const layout = value && layoutDimension(rule, figure, view.toScreen, centre);
    if (!value || !layout) return null;
    const number = value.isAngle ? `${formatAngle(value.amount)}°` : formatLength(Math.abs(value.amount), units);
    const text = `${SIGNS[rule.type] ?? ""}${number}`;
    const state = conflicts.includes(id) ? "sk-conflict" : selected.includes(id) ? "sk-selected" : "";
    const edit = () => {
      if (!isLocked) openInput({ rule, constraint: id, formula });
    };
    return (
      <g
        key={id}
        className={`sk-dimension ${state}`}
        data-constraint={id}
        role="button"
        tabIndex={0}
        aria-label={`${RULE_LABELS[rule.type].label} ${text}`}
        onPointerDown={(event) => event.stopPropagation()}
        onClick={(event) => toggleSelected(id, event.ctrlKey || event.shiftKey)}
        onDoubleClick={edit}
        onKeyDown={(event) => {
          if (event.key === "Enter") edit();
        }}
      >
        {formula !== undefined && <title>{`= ${formula}`}</title>}
        {/* A line begins at the very point that it measures, and would keep it from being selected. */}
        <g pointerEvents="none">
          {layout.lines.map(([[x1, y1], [x2, y2]], index) => (
            <line key={index} x1={x1} y1={y1} x2={x2} y2={y2} />
          ))}
        </g>
        <text x={layout.label[0]} y={layout.label[1]}>
          {followed(text, formula)}
        </text>
      </g>
    );
  });
}
