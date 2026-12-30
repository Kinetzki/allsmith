import type { SketchPreview } from "../../../shared/contract";
import { buildFigure } from "../model/figure";
import type { SketchView } from "../model/view";
import type { OpenSketch } from "../useSketch";
import { outlineOf, path } from "./EntityShapes";

interface ProposedShapesProps {
  open: OpenSketch;
  view: SketchView;
  preview: SketchPreview;
}

/** What a click would bring, over what would go for it. */
export function ProposedShapes({ open: { sketch, figure }, view, preview: { entities } }: ProposedShapesProps) {
  const { shapes } = buildFigure({ ...sketch, entities }, undefined, "");
  return (
    <g pointerEvents="none">
      {shapes.map((shape) => {
        const className = shape.type !== "point" && shape.construction ? "sk-proposed sk-helping" : "sk-proposed";
        if (shape.type !== "point") return <path key={shape.id} className={className} d={path(outlineOf(shape, view.perPixel), view)} />;
        const at = figure.byId.has(shape.id) ? undefined : view.toScreen(shape.at);
        return at && <circle key={shape.id} className={className} cx={at[0]} cy={at[1]} r={3} />;
      })}
    </g>
  );
}
