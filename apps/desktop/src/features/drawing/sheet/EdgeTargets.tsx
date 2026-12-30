import { memo } from "react";

import type { ViewId } from "../../../shared/contract";
import { onPaper } from "../model/axes";
import { isSameEdge } from "../model/dimensions";
import type { ViewEdge } from "../model/edges";
import type { ViewGeometry } from "../useViewGeometry";
import { pathOf } from "./geometry";

interface EdgeTargetsProps {
  view: ViewId;
  geometry: ViewGeometry;
  scale: number;
  picks: ViewEdge[];
  /** Millimetres on the paper that are easy to hit. */
  reach: number;
  /** False when the click means a place on the sheet and not the edge. */
  onPick(view: ViewId, edge: ViewEdge): boolean;
}

/**
 * Wide invisible lines over the drawn ones. The nearest edge to the reader lies on top. There can be thousands, too many
 * to go through again for every letter of a note and every step of the pointer.
 */
export const EdgeTargets = memo(function EdgeTargets(props: EdgeTargetsProps) {
  const { view, geometry, scale, picks, reach, onPick } = props;
  const { edges, origin } = geometry;
  const nearestLast = [...edges].sort((a, b) => a.depth - b.depth);
  return (
    <g className="dw-edges">
      {nearestLast.map((edge) => {
        const { instance, shape } = edge.target;
        return (
          <path
            key={JSON.stringify([instance, shape])}
            className={picks.some((pick) => isSameEdge(pick, edge)) ? "dw-edge dw-edge-picked" : "dw-edge"}
            d={pathOf([onPaper(edge.points, origin, scale)])}
            strokeWidth={reach}
            data-edge={shape.name}
            onPointerDown={(event) => {
              if (event.button === 0 && onPick(view, edge)) event.stopPropagation();
            }}
          />
        );
      })}
    </g>
  );
});
