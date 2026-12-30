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

/** Blue while it can still move, dark once fully constrained, and purple where it follows the body. */
export function EntityShapes({ figure, view, selected, conflicting, going, hovered }: EntityShapesProps) {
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
  const curves = figure.shapes.filter((shape) => shape.type !== "point");
  const points = figure.shapes.filter((shape) => shape.type === "point");
  return (
    <>
      {curves.map((shape) => (
        <path key={shape.id} className={classFor(shape)} data-entity={shape.id} d={path(outlineOf(shape), view)} />
      ))}
      {points.map((shape) => {
        const at = view.toScreen(shape.at);
        return at && <circle key={shape.id} className={classFor(shape)} data-entity={shape.id} cx={at[0]} cy={at[1]} r={3} />;
      })}
    </>
  );
}

export function outlineOf(shape: SketchShape): Vec2[] {
  if (shape.type === "point") return [];
  return shape.type === "line" ? [shape.from, shape.to] : round(shape.middle, shape.radius, shape.startAngle, shape.sweep);
}

export function path(points: Vec2[], view: SketchView): string {
  const onScreen = points.map(view.toScreen).filter((at) => at !== undefined);
  return onScreen.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x.toFixed(2)} ${y.toFixed(2)}`).join("");
}
