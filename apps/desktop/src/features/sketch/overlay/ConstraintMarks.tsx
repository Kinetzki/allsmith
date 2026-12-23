import type { Sketch } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { ICON_PATHS } from "../../../shared/icons/paths";
import { toggleSelected } from "../editor";
import { RULE_LABELS, ruleEntities, ruleValue } from "../model/constraints";
import { type Figure, pointOnRound, type SketchShape } from "../model/figure";
import type { SketchView } from "../model/view";

const SPACING = 16;
const DISTANCE = 13;

interface ConstraintMarksProps {
  sketch: Sketch;
  figure: Figure;
  view: SketchView;
  selected: string[];
  conflicts: string[];
}

/** Small symbols beside the shapes that a constraint without a number holds together. */
export function ConstraintMarks({ sketch, figure, view, selected, conflicts }: ConstraintMarksProps) {
  const used = new Map<string, number>();
  return sketch.constraints
    .filter(({ rule }) => !ruleValue(rule))
    .flatMap(({ id, rule }) => {
      const { label, icon } = RULE_LABELS[rule.type];
      const state = conflicts.includes(id) ? "sk-conflict" : selected.includes(id) ? "sk-selected" : "";
      return markedEntities(ruleEntities(rule), figure).flatMap((shape) => {
        const anchor = view.toScreen(anchorOf(shape));
        if (!anchor) return [];
        const order = used.get(shape.id) ?? 0;
        used.set(shape.id, order + 1);
        const [x, y] = [anchor[0] + DISTANCE + order * SPACING - 7, anchor[1] - DISTANCE - 7];
        return [
          <g
            key={`${id}/${shape.id}`}
            className={`sk-mark ${state}`}
            data-constraint={id}
            transform={`translate(${x.toFixed(1)} ${y.toFixed(1)})`}
            onPointerDown={(event) => event.stopPropagation()}
            onClick={(event) => toggleSelected(id, event.ctrlKey || event.shiftKey)}
          >
            <title>{label}</title>
            <rect width={14} height={14} rx={2} />
            <path d={ICON_PATHS[icon]} transform="translate(1.5 1.5) scale(0.6875)" />
          </g>,
        ];
      });
    });
}

/** One mark per curve. Constraints between points only get one mark in total. */
function markedEntities(ids: string[], figure: Figure): SketchShape[] {
  const shapes = ids.flatMap((id) => figure.byId.get(id) ?? []);
  const curves = shapes.filter((shape) => shape.type !== "point");
  return curves.length > 0 ? curves : shapes.slice(0, 1);
}

function anchorOf(shape: SketchShape): Vec2 {
  if (shape.type === "point") return shape.at;
  if (shape.type === "line") return [(shape.from[0] + shape.to[0]) / 2, (shape.from[1] + shape.to[1]) / 2];
  return pointOnRound(shape, shape.startAngle + shape.sweep / 3);
}
