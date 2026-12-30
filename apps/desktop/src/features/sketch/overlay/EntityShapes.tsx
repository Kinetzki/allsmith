import { memo, useMemo } from "react";

import type { Vec2 } from "../../../shared/geometry/vector";
import { round } from "../model/drafting";
import type { Figure, SketchShape } from "../model/figure";
import type { SketchView } from "../model/view";

interface EntityShapesProps {
  figure: Figure;
  view: SketchView;
  selected: string[];
  conflicting: ReadonlySet<string>;
  /** What would go, or get another form. */
  going: ReadonlySet<string>;
  hovered: string | undefined;
}

/**
 * Blue while it can still move, dark once fully constrained, and purple where it follows the body. Drawings of other
 * programs have thousands of curves, so they are not worked out again whenever the pointer moves.
 */
export const EntityShapes = memo(function EntityShapes(props: EntityShapesProps) {
  const { figure, view, selected, conflicting, going, hovered } = props;
  const { curves, points } = useMemo(() => placed(figure, view), [figure, view]);
  const classFor = (shape: SketchShape) =>
    [
      "sk-entity",
      shape.isFree ? "sk-free" : "sk-fixed",
      shape.construction && "sk-construction",
      shape.isTaken && "sk-taken",
      hovered === shape.id && "sk-hovered",
      selected.includes(shape.id) && "sk-selected",
      conflicting.has(shape.id) && "sk-conflict",
      going.has(shape.id) && "sk-going",
    ]
      .filter(Boolean)
      .join(" ");
  return (
    <>
      {curves.map(({ shape, d }) => (
        <path key={shape.id} className={classFor(shape)} data-entity={shape.id} d={d} />
      ))}
      {points.map(({ shape, at: [x, y] }) => (
        <circle key={shape.id} className={classFor(shape)} data-entity={shape.id} cx={x} cy={y} r={3} />
      ))}
    </>
  );
});

function placed({ shapes }: Figure, view: SketchView) {
  const curves: { shape: SketchShape; d: string }[] = [];
  const points: { shape: SketchShape; at: Vec2 }[] = [];
  for (const shape of shapes) {
    const at = shape.type === "point" ? view.toScreen(shape.at) : undefined;
    if (shape.type !== "point") curves.push({ shape, d: path(outlineOf(shape, view.perPixel), view) });
    else if (at) points.push({ shape, at });
  }
  return { curves, points };
}

export function outlineOf(shape: SketchShape, perPixel: number): Vec2[] {
  if (shape.type === "point") return [];
  if (shape.type === "line") return [shape.from, shape.to];
  return round(shape.middle, shape.radius, shape.startAngle, shape.sweep, perPixel);
}

export function path(points: Vec2[], view: SketchView): string {
  const onScreen = points.map(view.toScreen).filter((at) => at !== undefined);
  return onScreen.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x.toFixed(2)} ${y.toFixed(2)}`).join("");
}
