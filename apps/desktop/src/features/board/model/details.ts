import type {
  Area,
  Board,
  DisplayUnits,
  LayerDrawing,
  LooseFootprint,
  Placement,
  Project,
  Shape,
  Track,
  Via,
  ViaRings,
} from "../../../shared/contract";
import type { Details } from "../../../shared/flat/DetailsPanel";
import { componentFacts, nameIn, statusFact } from "../../../shared/flat/facts";
import { distance2 } from "../../../shared/geometry/vector";
import { TITLES } from "../../../shared/model/captions";
import type { Fact, Option } from "../../../shared/ui";
import { formatAngle } from "../../../shared/units/angle";
import { formatLengthWithUnit, formatPosition } from "../../../shared/units/length";
import { plainName } from "../layers/names";
import { layersIn } from "../layers/stack";
import type { BoardItem, CaptionItem } from "./items";
import { turnedOver } from "./standing";

const SHAPES: Record<Shape["type"], string> = {
  lines: "Line",
  polygon: "Polygon",
  rectangle: "Rectangle",
  circle: "Circle",
  arc: "Arc",
  curve: "Curve",
};

/** The layers on which a via has copper around its hole. */
export const RINGS: Option<ViaRings>[] = [
  { value: "all", label: "On every layer" },
  { value: "joined_and_ends", label: "Where joined, and at both ends" },
  { value: "joined", label: "Only where joined" },
];

const netFact = (net: string | null | undefined): Fact => ["Net", net ?? "None"];

/** What an item on a board is, and what matters about it. */
export function detailsOf(project: Project, board: Board, item: BoardItem): Details {
  const { units } = project;
  switch (item.type) {
    case "component": {
      const { component, placement } = item;
      return {
        title: "Component",
        facts: [
          ...componentFacts(project, component),
          ...(placement ? placeFacts(placement, units) : []),
          ...statusFact(
            !component.fitted && "not fitted",
            placement?.locked && "locked",
            !placement && "no place yet",
          ),
        ],
      };
    }
    case "loose":
      return { title: "Footprint", facts: looseFacts(project, item.loose) };
    case "caption": {
      const { caption, of } = item;
      return { title: TITLES[caption], facts: [["Text", of[caption] || "None"], ...captionFacts(project, item)] };
    }
    case "pad":
      return { title: "Pad", facts: [["Number", item.pad.number || "None"], ["Component", item.component.reference]] };
    case "loose_pad": {
      const { pad, loose } = item;
      return {
        title: "Pad",
        facts: [
          ["Number", pad.number || "None"],
          netFact(loose.pads[pad.number]),
          ["Footprint", loose.reference || nameIn(project.footprints, loose.footprint)],
        ],
      };
    }
    case "track":
      return { title: "Track", facts: trackFacts(item.track, units) };
    case "via":
      return { title: "Via", facts: viaFacts(item.via, units) };
    case "area": {
      const isCopper = item.area.kind.type === "copper";
      return { title: isCopper ? "Copper area" : "Keep-out area", facts: areaFacts(item.area, board) };
    }
    case "text": {
      const { layer, text } = item.text.text;
      return { title: "Text", facts: [["Text", text || "None"], ["Layer", plainName(layer)]] };
    }
    case "drawing": {
      const { drawing, net } = item.drawing;
      return {
        title: "Drawing",
        facts: [
          shapeFact(drawing),
          ["Layer", plainName(drawing.layer)],
          ...(net === null ? [] : [netFact(net)]),
        ],
      };
    }
    case "net":
      return { title: "Net", facts: [["Name", item.net]] };
  }
}

const placeFacts = ({ at, angle, side }: Pick<Placement, "at" | "angle" | "side">, units: DisplayUnits): Fact[] => [
  ["Side", side === "front" ? "Front" : "Back"],
  ["Position", formatPosition(at, units)],
  ["Angle", `${formatAngle(angle)}°`],
];

const looseFacts = ({ footprints, units }: Project, loose: LooseFootprint): Fact[] => [
  ["Reference", loose.reference || "None"],
  ["Value", loose.value || "None"],
  ["Footprint", nameIn(footprints, loose.footprint)],
  ...placeFacts(loose, units),
  ...statusFact(!loose.fitted && "not fitted", loose.locked && "locked"),
];

const trackFacts = (track: Track, units: DisplayUnits): Fact[] => [
  netFact(track.net),
  layerFact(track),
  ["Width", formatLengthWithUnit(track.width, units)],
  lengthFact(track, units),
];

/** Where a track runs, which cannot be changed about it. */
export const courseFacts = (track: Track, units: DisplayUnits): Fact[] => [layerFact(track), lengthFact(track, units)];

const layerFact = ({ layer }: Track): Fact => ["Layer", plainName(layer)];
const lengthFact = ({ from, to }: Track, units: DisplayUnits): Fact => [
  "Length",
  formatLengthWithUnit(distance2(from, to), units),
];

const viaFacts = (via: Via, units: DisplayUnits): Fact[] => [
  netFact(via.net),
  ["Diameter", formatLengthWithUnit(via.diameter, units)],
  ["Hole", formatLengthWithUnit(via.hole, units)],
  reachFact(via),
];

export const reachFact = ({ from, to }: Via): Fact => ["Layers", `${plainName(from)} to ${plainName(to)}`];

export const shapeFact = ({ shape }: LayerDrawing): Fact => ["Shape", SHAPES[shape.type]];

/** Where the reference or value of a footprint is, and whose it is. */
export const captionFacts = ({ footprints }: Project, { of, footing, text }: CaptionItem): Fact[] => [
  ["Layer", plainName(footing.side === "front" ? text.layer : turnedOver(text.layer))],
  "pads" in of ? ["Footprint", of.reference || nameIn(footprints, of.footprint)] : ["Component", of.reference],
];

const areaFacts = ({ name, kind, layers }: Area, board: Board): Fact[] => [
  ["Name", name || "None"],
  ...(kind.type === "copper" ? [netFact(kind.net)] : []),
  ["Layers", layersIn(layers, board).map(plainName).join(", ")],
];
