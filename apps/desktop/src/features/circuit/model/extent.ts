import type { Label } from "../../../shared/contract";
import { smallestAround, type Surrounding } from "../../../shared/flat/around";
import { type Box, boxAround, boxCorners, grown, isCrossing, isInside, isTouching } from "../../../shared/flat/box";
import { sum } from "../../../shared/flat/grid";
import { turned } from "../../../shared/flat/hold";
import { pointsOf } from "../../../shared/flat/shapes";
import { cornersOfText, LETTER_WIDTH } from "../../../shared/flat/textExtent";
import type { Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { CAPTIONS } from "../../../shared/model/captions";
import { captionOf, nameOfUnit } from "./items";
import { LETTER_HEIGHT } from "./looks";
import type { OpenPage } from "./open";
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
    ...named("text", texts.filter(({ text, place }) => isMeant(boxAround(cornersOfText(text, place))))),
  ];
}

/** What a click is meant for. Where nothing is drawn, that is the smallest text around the place (A257). */
export const meantAt = (open: OpenPage, { at, item }: Spot): string | undefined =>
  item ?? smallestAround(open, textsOn, at);

function textsOn({ project, circuit, page }: OpenPage): Surrounding[] {
  const captions = circuit.components.flatMap((component) =>
    component.units.flatMap((unit) => {
      if (unit.page !== page.id) return [];
      return CAPTIONS.flatMap((caption) => {
        const place = captionOf(project, component, unit, caption);
        if (!place || place.hidden) return [];
        const words = caption === "reference" ? nameOfUnit(project, component, unit.unit) : component.value;
        const corners = cornersOfText(words, place).map((corner) => onPage(unit, corner));
        return { item: `${caption}:${component.id}:${unit.unit}`, corners };
      });
    }),
  );
  const labels = page.labels.flatMap((label) => {
    const extent = extentOfLabel(label);
    return extent ? { item: `label:${label.id}`, corners: boxCorners(extent) } : [];
  });
  const texts = page.texts.map(({ id, text, place }) => ({ item: `text:${id}`, corners: cornersOfText(text, place) }));
  return [...captions, ...labels, ...texts];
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
