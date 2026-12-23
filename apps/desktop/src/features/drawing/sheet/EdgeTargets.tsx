import type { Vec2 } from "../../../shared/geometry/vector";
import { isSameEdge } from "../model/dimensions";
import type { ViewEdge } from "../model/edges";
import type { ViewGeometry } from "../useViewGeometry";
import { pathOf } from "./geometry";

interface EdgeTargetsProps {
  geometry: ViewGeometry;
  scale: number;
  picks: ViewEdge[];
  /** Millimetres on the paper that are easy to hit. */
  reach: number;
  onPick(edge: ViewEdge): void;
}

/** Wide invisible lines over the drawn ones. The nearest edge to the reader lies on top. */
export function EdgeTargets({ geometry: { edges, origin }, scale, picks, reach, onPick }: EdgeTargetsProps) {
  const onPaper = (points: Vec2[]): Vec2[] => points.map(([x, y]) => [origin[0] + x * scale, origin[1] + y * scale]);
  const nearestLast = [...edges].sort((a, b) => a.depth - b.depth);
  return (
    <g className="dw-edges">
      {nearestLast.map((edge) => {
        const { instance, shape } = edge.target;
        return (
          <path
            key={JSON.stringify([instance, shape])}
            className={picks.some((pick) => isSameEdge(pick, edge)) ? "dw-edge dw-edge-picked" : "dw-edge"}
            d={pathOf([onPaper(edge.points)])}
            strokeWidth={reach}
            data-edge={shape.name}
            onPointerDown={(event) => {
              if (event.button !== 0) return;
              event.stopPropagation();
              onPick(edge);
            }}
          />
        );
      })}
    </g>
  );
}
