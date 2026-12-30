import type { Shape } from "../../../shared/contract";
import { smallestAround, type Surrounding } from "../../../shared/flat/around";
import { type Box, boxAround, boxCorners, grown, isCrossing, isInside, isTouching } from "../../../shared/flat/box";
import { sizeOf } from "../../../shared/flat/ring";
import { pointsOf } from "../../../shared/flat/shapes";
import { cornersOfText } from "../../../shared/flat/textExtent";
import type { Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { CAPTIONS } from "../../../shared/model/captions";
import { layersIn } from "../layers/stack";
import { captionOf } from "./captions";
import { isOnBack } from "./marks";
import type { OpenBoard } from "./open";
import { cornersOf } from "./pads";
import { onBoard, type Stand, type Standing, standingOn, turnedOver } from "./standing";

/** What lies in a box completely, or everything that it touches. Only what can be seen counts. */
export function itemsIn(open: OpenBoard, box: Box, takesTouched: boolean): string[] {
  const { project, board } = open;
  const isShown = shownIn(open);
  const isMeant = (extent: Box | undefined) =>
    extent !== undefined && (takesTouched ? isTouching(extent, box) : isInside(extent, box));
  const isMet = (points: Vec2[], isClosed: boolean) =>
    takesTouched ? linesOf(points, isClosed).some(([from, to]) => isCrossing(from, to, box)) : isMeant(boxAround(points));
  const named = (type: string, items: { id: string }[]) => items.map(({ id }) => `${type}:${id}`);
  return [
    ...standingOn(project, board).flatMap((standing) => {
      const corners = seenOf(standing, isShown).map((point) => onBoard(standing.stand, point));
      return isMeant(boxAround(corners)) ? standing.item : [];
    }),
    ...named("track", board.tracks.filter(({ layer, from, to }) => isShown(layer) && isMet([from, to], false))),
    ...named("via", board.vias.filter(({ at, diameter }) =>
      isShown("*.Cu") && isMeant(grown({ min: at, max: at }, diameter / 2)),
    )),
    ...named("area", board.areas.filter(({ layers, outline }) => isShown(...layers) && isMet(outline, true))),
    ...named("text", board.texts.filter(({ text: { layer, text, place } }) =>
      isShown(layer) && isMeant(boxAround(cornersOfText(text, place, isOnBack(layer)))),
    )),
    ...named("drawing", board.drawings.filter(({ drawing: { layer, shape } }) =>
      isShown(layer) && (hasLines(shape) ? isMet(shape.points, shape.type === "polygon") : isMeant(boxAround(pointsOf(shape)))),
    )),
  ];
}

/**
 * What a click is meant for. Where nothing is drawn, or only an area, that is the smallest thing around the place, such
 * as a text between its letters or a footprint between its pads (A257).
 */
export function meantAt(open: OpenBoard, { at, item }: Spot): string | undefined {
  const area = open.board.areas.find(({ id }) => item === `area:${id}`);
  if (item !== undefined && !area) return item;
  return smallestAround(open, surroundingsOn, at, area && sizeOf(area.outline)) ?? item;
}

function surroundingsOn(open: OpenBoard): Surrounding[] {
  const { project, board } = open;
  const isShown = shownIn(open);
  // A board can have hundreds of the same footprint.
  const extents = new Map<string, Box | undefined>();
  const extentOf = (standing: Standing) => {
    const kind = `${standing.stand.side} ${standing.footprint?.id}`;
    if (!extents.has(kind)) extents.set(kind, boxAround(seenOf(standing, isShown)));
    return extents.get(kind);
  };
  const footprints = standingOn(project, board).flatMap((standing) => {
    const { item, of, stand, footprint } = standing;
    const placed = (corners: Vec2[]) => corners.map((corner) => onBoard(stand, corner));
    const extent = extentOf(standing);
    const captions = CAPTIONS.flatMap((caption) => {
      const text = captionOf(footprint, stand, caption);
      if (!text || text.place.hidden || !isShown(asSeen(stand, text.layer))) return [];
      const corners = placed(cornersOfText(of[caption], text.place, isOnBack(text.layer)));
      return { item: `${caption}:${item}`, corners };
    });
    return extent ? [{ item, corners: placed(boxCorners(extent)) }, ...captions] : captions;
  });
  const texts = board.texts.flatMap(({ id, text: { layer, text, place } }) =>
    isShown(layer) && !place.hidden
      ? { item: `text:${id}`, corners: cornersOfText(text, place, isOnBack(layer)) }
      : [],
  );
  return [...footprints, ...texts];
}

type IsShown = (...layers: string[]) => boolean;

/** Tells whether one of these layers can be seen. */
export const shownIn = ({ board, view }: OpenBoard): IsShown => (...layers) =>
  layersIn(layers, board).some((layer) => view.layers.includes(layer));

/** What a footprint reaches to on the layers that are shown, as it has it itself. Without reference and value. */
function seenOf({ stand, footprint }: Standing, isShown: IsShown): Vec2[] {
  const isSeen = (layers: string[]) => isShown(...layers.map((layer) => asSeen(stand, layer)));
  return [
    ...(footprint?.pads ?? []).filter(({ layers }) => isSeen(layers)).flatMap(cornersOf),
    ...(footprint?.drawings ?? []).filter(({ layer }) => isSeen([layer])).flatMap(({ shape }) => pointsOf(shape)),
  ];
}

/** The layer of the board on which something of a footprint lies. */
export const asSeen = ({ side }: Stand, layer: string): string => (side === "front" ? layer : turnedOver(layer));

const hasLines = (shape: Shape): shape is Extract<Shape, { type: "lines" | "polygon" }> =>
  shape.type === "lines" || shape.type === "polygon";

/** From each point to the next, and back to the first one. */
export const linesOf = (points: Vec2[], isClosed: boolean): [Vec2, Vec2][] =>
  points.flatMap((from, index): [Vec2, Vec2][] => {
    const to = points[index + 1] ?? (isClosed ? points[0] : undefined);
    return to ? [[from, to]] : [];
  });
