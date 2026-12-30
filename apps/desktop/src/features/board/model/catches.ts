import type { BoardOutline, Shape } from "../../../shared/contract";
import { boxCorners } from "../../../shared/flat/box";
import type { Spot } from "../../../shared/flat/tool";
import { distance2, middle2, type Vec2 } from "../../../shared/geometry/vector";
import { ringsOf } from "./areas";
import { EDGE } from "./edge";
import { asSeen, linesOf, shownIn } from "./extent";
import type { OpenBoard } from "./open";
import { onBoard, standingOn } from "./standing";

/** So near to the pointer, in pixels, a place catches the click. */
const REACH = 8;

/**
 * Places that a click is likely meant for: the middles of pads, vias and circles, and the ends, corners and middles of
 * lines (A783). Only what can be seen counts. `outline` is the edge in shapes of its own.
 */
export function catchesOn(open: OpenBoard, outline: BoardOutline): Vec2[] {
  const { project, board } = open;
  const isShown = shownIn(open);
  const drawings = [
    ...board.drawings.map(({ drawing }) => drawing),
    ...(outline.type === "own" ? outline.shapes.map((shape) => ({ layer: EDGE, shape })) : []),
  ];
  return [
    ...standingOn(project, board).flatMap(({ stand, footprint }) => {
      const pads = footprint?.pads.filter(({ layers }) => isShown(...layers.map((layer) => asSeen(stand, layer))));
      return pads?.map(({ at }) => onBoard(stand, at)) ?? [];
    }),
    ...(isShown("*.Cu") ? board.vias.map(({ at }) => at) : []),
    ...board.tracks.filter(({ layer }) => isShown(layer)).flatMap(({ from, to }) => along([from, to], false)),
    ...board.areas.filter(({ layers }) => isShown(...layers)).flatMap(ringsOf).flatMap((ring) => along(ring, true)),
    ...drawings.filter(({ layer }) => isShown(layer)).flatMap(({ shape }) => placesOf(shape)),
  ];
}

/** The nearest one, if it is near enough. */
export function caughtAt(places: Vec2[], { at, perPixel }: Pick<Spot, "at" | "perPixel">): Vec2 | undefined {
  let [found, least]: [Vec2 | undefined, number] = [undefined, REACH * perPixel];
  for (const place of places) {
    const distance = distance2(place, at);
    if (distance <= least) [found, least] = [place, distance];
  }
  return found;
}

function placesOf(shape: Shape): Vec2[] {
  switch (shape.type) {
    case "lines":
      return along(shape.points, false);
    case "polygon":
      return along(shape.points, true);
    case "rectangle":
      return [...along(boxCorners({ min: shape.from, max: shape.to }), true), middle2(shape.from, shape.to)];
    case "circle":
      return [shape.center];
    case "arc":
      return [shape.start, shape.middle, shape.end];
    case "curve":
      // The points between the ends only pull at it.
      return [shape.points[0], shape.points.at(-1)].filter((point) => point !== undefined);
  }
}

const along = (points: Vec2[], isClosed: boolean): Vec2[] => [
  ...points,
  ...linesOf(points, isClosed).map(([from, to]) => middle2(from, to)),
];
