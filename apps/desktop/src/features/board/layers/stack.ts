import { type Board, type Footprint, layerColors, type Project } from "../../../shared/contract";
import { componentsOn, footprintOf } from "../model/lookup";
import { turnedOver } from "../model/standing";

/** What every board has besides copper and its edge, in the order of the list. */
const ON_BOTH_SIDES = ["SilkS", "Mask", "Paste", "CrtYd", "Fab"];

/** From the front to the back. */
export const copperOf = ({ copper_layers: count }: Pick<Board, "copper_layers">): string[] => [
  "F.Cu",
  ...Array.from({ length: count - 2 }, (_, index) => `In${index + 1}.Cu`),
  "B.Cu",
];

/** Each by its own name, where `*.Cu` stands for all copper of the board and `*.Mask` for both sides. */
export const layersIn = (layers: string[], board: Board): string[] =>
  layers.flatMap((layer) => {
    if (layer === "*.Cu") return copperOf(board);
    return layer.startsWith("*") ? [layer.replace("*", "F"), layer.replace("*", "B")] : [layer];
  });

/** The layers that every board has, and then those on which something of this one lies. */
export function layersOf(project: Project, board: Board): string[] {
  const always = new Set([
    ...copperOf(board),
    ...ON_BOTH_SIDES.flatMap((kind) => [`F.${kind}`, `B.${kind}`]),
    "Edge.Cuts",
  ]);
  const used = usedLayers(project, board);
  return [...always, ...Object.keys(layerColors).filter((layer) => used.has(layer) && !always.has(layer))];
}

function usedLayers(project: Project, board: Board): Set<string> {
  const used = new Set<string>([
    ...board.drawings.map(({ drawing }) => drawing.layer),
    ...board.texts.map(({ text }) => text.layer),
    ...board.areas.flatMap(({ layers }) => layersIn(layers, board)),
  ]);
  const sides = new Map(board.placements.map(({ component, side }) => [component, side]));
  const placed = [
    ...componentsOn(project, board).map(({ id, footprint }) => ({ footprint, side: sides.get(id) ?? "front" })),
    ...board.loose,
  ];
  const known = new Map<string | null, string[]>();
  for (const { footprint, side } of placed) {
    const layers = known.get(footprint) ?? layersIn(layersOn(footprintOf(project, footprint)), board);
    known.set(footprint, layers);
    for (const layer of layers) used.add(side === "front" ? layer : turnedOver(layer));
  }
  return used;
}

/** Whatever a footprint has something on, as it was drawn for the front. */
export const layersOn = (footprint: Footprint | undefined): string[] => {
  if (!footprint) return [];
  const { pads, drawings, texts, reference_text: reference, value_text: value } = footprint;
  const single = [...drawings, ...texts, reference, value].map(({ layer }) => layer);
  return [...new Set([...single, ...pads.flatMap(({ layers }) => layers)])];
};
