import type { Shape } from "../../../shared/contract";
import { areaOf, type Box, boxAround, grown, isCrossing, isInside, isTouching } from "../../../shared/flat/box";
import { pointsOf } from "../../../shared/flat/shapes";
import { extentOfText } from "../../../shared/flat/textExtent";
import type { Vec2 } from "../../../shared/geometry/vector";
import { layersIn } from "../layers/stack";
import type { OpenBoard } from "./open";
import { cornersOf } from "./pads";
import { fromBoard, onBoard, type Standing, standingOn, turnedOver } from "./standing";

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
      isShown(layer) && isMeant(extentOfText(text, place)),
    )),
    ...named("drawing", board.drawings.filter(({ drawing: { layer, shape } }) =>
      isShown(layer) && (hasLines(shape) ? isMet(shape.points, shape.type === "polygon") : isMeant(boxAround(pointsOf(shape)))),
    )),
  ];
}

/** The footprint that lies around a place, such as between its pads. The smallest when there are several. */
export function footprintAround(open: OpenBoard, place: Vec2): string | undefined {
  const isShown = shownIn(open);
  const around = standingOn(open.project, open.board).flatMap((standing) => {
    const extent = boxAround(seenOf(standing, isShown));
    const at = fromBoard(standing.stand, place);
    return extent && isInside({ min: at, max: at }, extent) ? { item: standing.item, size: areaOf(extent) } : [];
  });
  return around.sort((a, b) => a.size - b.size)[0]?.item;
}

type IsShown = (...layers: string[]) => boolean;

const shownIn = ({ board, view }: OpenBoard): IsShown => (...layers) =>
  layersIn(layers, board).some((layer) => view.layers.includes(layer));

/** What a footprint reaches to on the layers that are shown, as it has it itself. Without reference and value. */
function seenOf({ stand, footprint }: Standing, isShown: IsShown): Vec2[] {
  const isSeen = (layers: string[]) => isShown(...(stand.side === "front" ? layers : layers.map(turnedOver)));
  return [
    ...(footprint?.pads ?? []).filter(({ layers }) => isSeen(layers)).flatMap(cornersOf),
    ...(footprint?.drawings ?? []).filter(({ layer }) => isSeen([layer])).flatMap(({ shape }) => pointsOf(shape)),
  ];
}

const hasLines = (shape: Shape): shape is Extract<Shape, { type: "lines" | "polygon" }> =>
  shape.type === "lines" || shape.type === "polygon";

/** From each point to the next, and back to the first one. */
const linesOf = (points: Vec2[], isClosed: boolean): [Vec2, Vec2][] =>
  points.flatMap((from, index): [Vec2, Vec2][] => {
    const to = points[index + 1] ?? (isClosed ? points[0] : undefined);
    return to ? [[from, to]] : [];
  });
