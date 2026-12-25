import type { Area, AreaFill, AreaKind, Board, Forbidden, Project } from "../../../shared/contract";
import { boxAround, boxCorners, grown } from "../../../shared/flat/box";
import { pointsOf } from "../../../shared/flat/shapes";
import type { Vec2 } from "../../../shared/geometry/vector";
import { newId } from "../../../shared/model/ids";
import { edgeOf } from "./edge";
import { cornersOf } from "./pads";
import { onBoard, standingOn } from "./standing";

/** KiCad's values, in millimetres (A133). */
const USUAL_FILL: AreaFill = {
  clearance: 0.5,
  min_width: 0.25,
  pads: "spokes",
  spoke_gap: 0.5,
  spoke_width: 0.5,
  islands: "remove",
};

/** Whoever keeps copper out of a place can still put components there. */
const USUALLY_FORBIDDEN: Forbidden = { tracks: true, vias: true, pads: false, areas: true, components: false };

export const copperOn = (net: string | null): AreaKind => ({ type: "copper", net, priority: 0, fill: USUAL_FILL });
export const KEEP_OUT: AreaKind = { type: "keepout", forbids: USUALLY_FORBIDDEN };

export const newArea = (kind: AreaKind, layer: string, outline: Vec2[]): Area => ({
  id: newId(),
  name: "",
  layers: [layer],
  outline,
  cutouts: [],
  kind,
});

/** The corners of an area: first those of its outline, then those of everything that is cut out of it. */
export const ringsOf = ({ outline, cutouts }: Area): Vec2[][] => [outline, ...cutouts];

export const withRing = (area: Area, ring: number, corners: Vec2[]): Area =>
  ring === 0 ? { ...area, outline: corners } : { ...area, cutouts: area.cutouts.with(ring - 1, corners) };

/** The rectangle around the edge of a board, or around everything on one that has none. Nothing when it is empty. */
export function aroundBoard(project: Project, board: Board): Vec2[] | undefined {
  const extent = edgeOf(board.outline)?.extent ?? boxAround(everythingOn(project, board));
  return extent && boxCorners(extent);
}

function everythingOn(project: Project, board: Board): Vec2[] {
  const wide = (places: Vec2[], width: number) => {
    const extent = boxAround(places);
    return extent ? boxCorners(grown(extent, width / 2)) : [];
  };
  return [
    ...standingOn(project, board).flatMap(({ stand, footprint }) =>
      [
        ...(footprint?.pads.flatMap(cornersOf) ?? []),
        ...(footprint?.drawings.flatMap(({ shape }) => pointsOf(shape)) ?? []),
      ].map((place) => onBoard(stand, place)),
    ),
    ...board.tracks.flatMap(({ from, to, width }) => wide([from, to], width)),
    ...board.vias.flatMap(({ at, diameter }) => wide([at], diameter)),
    ...board.drawings.flatMap(({ drawing }) => pointsOf(drawing.shape)),
  ];
}
