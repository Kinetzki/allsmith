import type { Label } from "../../../shared/contract";
import { type Box, boxAround, grown, isCrossing, isInside, isTouching } from "../../../shared/flat/box";
import { sum } from "../../../shared/flat/grid";
import { turned } from "../../../shared/flat/hold";
import { pointsOf } from "../../../shared/flat/shapes";
import { extentOfText, LETTER_WIDTH } from "../../../shared/flat/textExtent";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { OpenPage } from "./open";
import { LETTER_HEIGHT } from "./looks";
import { onPage, type Standing, standingOn } from "./standing";

/** From the middle of the box that is drawn for a missing symbol to its sides. */
const STAND_IN = 5.08;
/** Between a wire and the name above it. */
const NAME_GAP = 0.35;

/** What lies in a box completely, or everything that it touches. */
export function itemsIn(open: OpenPage, box: Box, takesTouched: boolean): string[] {
  const isMeant = (extent: Box | undefined) =>
    extent !== undefined && (takesTouched ? isTouching(extent, box) : isInside(extent, box));
  const { wires, labels, texts } = open.page;
  const named = (type: string, items: { id: string }[]) => items.map(({ id }) => `${type}:${id}`);
  return [
    ...standingOn(open).flatMap((standing) => (isMeant(extentOf(standing)) ? standing.item : [])),
    ...named("wire", wires.filter(({ from, to }) =>
      takesTouched ? isCrossing(from, to, box) : isMeant(boxAround([from, to])),
    )),
    ...named("label", labels.filter((label) => isMeant(extentOfLabel(label)))),
    ...named("text", texts.filter(({ text, place }) => isMeant(extentOfText(text, place)))),
  ];
}

/** Of the drawing and the pins, without reference and value, which can stand far away. */
export function extentOf({ stand, unit }: Standing): Box | undefined {
  if (!unit) return grown({ min: stand.at, max: stand.at }, STAND_IN);
  const drawn = unit.drawings.flatMap(({ shape }) => pointsOf(shape));
  return boxAround([...drawn, ...unit.pins.map(({ at }) => at)].map((place) => onPage(stand, place)));
}

function extentOfLabel({ net, at, turn }: Label): Box | undefined {
  const width = net.length * LETTER_HEIGHT * LETTER_WIDTH;
  const isUpright = turn === 90 || turn === 270;
  const [start, end] = turn >= 180 ? [-width, 0] : [0, width];
  const corners: Vec2[] = [
    [start, 0],
    [end, NAME_GAP + LETTER_HEIGHT],
  ];
  return boxAround(corners.map((corner) => sum(at, turned(corner, isUpright ? 90 : 0))));
}
