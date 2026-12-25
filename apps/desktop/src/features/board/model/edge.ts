import type { Board, BoardOutline, Project, Shape } from "../../../shared/contract";
import { type Box, boxAround, boxCorners } from "../../../shared/flat/box";
import { pointsOf } from "../../../shared/flat/shapes";
import type { Vec2 } from "../../../shared/geometry/vector";
import { loopsIn } from "./loops";
import { standingOn } from "./standing";

/** The layer that the edge is drawn on. */
export const EDGE = "Edge.Cuts";

interface Loop {
  shapes: Shape[];
  extent: Box;
}

/** How far a board reaches, and what is cut out of it. */
export interface Edge {
  extent: Box;
  cutouts: Loop[];
}

/** Nothing for a board without an edge of its own. The largest loop is the edge, and all others are cut out. */
export function edgeOf(outline: BoardOutline): Edge | undefined {
  if (outline.type !== "own") return undefined;
  const loops = loopsIn(outline.shapes).flatMap((shapes): Loop[] => {
    const extent = boxAround(shapes.flatMap(pointsOf));
    return extent ? [{ shapes, extent }] : [];
  });
  const [edge, ...cutouts] = loops.toSorted((a, b) => girthOf(b.extent) - girthOf(a.extent));
  return edge && { extent: edge.extent, cutouts };
}

const girthOf = ({ min, max }: Box): number => max[0] - min[0] + max[1] - min[1];

/** Another edge with the cut-outs of the old one that lie inside of it, and how many do not. */
export function withCutouts(shapes: Shape[], corners: Vec2[], before: BoardOutline) {
  const cutouts = edgeOf(before)?.cutouts ?? [];
  const kept = cutouts.filter(({ extent }) => boxCorners(extent).every((corner) => isWithin(corners, corner)));
  const outline: BoardOutline = { type: "own", shapes: [...shapes, ...kept.flatMap((cutout) => cutout.shapes)] };
  return { outline, kept: kept.length, lost: cutouts.length - kept.length };
}

/** Counts how often a line from the point to the right crosses the sides. */
function isWithin(corners: Vec2[], [x, y]: Vec2): boolean {
  const crossings = corners.filter((from, index) => {
    const to = corners[(index + 1) % corners.length] ?? from;
    if (from[1] > y === to[1] > y) return false;
    return x < from[0] + ((y - from[1]) / (to[1] - from[1])) * (to[0] - from[0]);
  });
  return crossings.length % 2 === 1;
}

/** Whether anything says where the board ends. Footprints can bring a part of the edge along. */
export const hasEdge = (project: Project, board: Board): boolean =>
  board.outline.type !== "none" ||
  standingOn(project, board).some(({ footprint }) => footprint?.drawings.some(({ layer }) => layer === EDGE));
