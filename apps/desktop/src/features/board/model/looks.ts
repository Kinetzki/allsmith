import { layerColors, type Track, type Via } from "../../../shared/contract";
import { crossAt } from "../../../shared/flat/marks";
import type { Color, Stroke } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";

/** Brighter than the front copper, which is red as well. */
export const FAULTY: Color = [255, 0, 0, 255];
const MARK: Color = [255, 255, 255, 255];
const VIA: Color = [236, 236, 236, 255];
const HOLE: Color = [227, 183, 46, 255];
/** From the middle of the mark at a mistake to its sides, in pixels. */
const MARK_REACH = 5;

/** The colour that the picture has for a layer. */
export function colorOf(layer: string): Color {
  const hex = Number.parseInt((layerColors[layer] ?? "#ffffff").slice(1, 7), 16);
  return [hex >> 16, (hex >> 8) & 255, hex & 255, 255];
}

export const trackStroke = ({ from, to, width, layer }: Track, isFaulty: boolean): Stroke => ({
  from,
  to,
  width,
  color: isFaulty ? FAULTY : colorOf(layer),
});

/** Lines have round ends, so that one without a length is a disc. */
const disc = (at: Vec2, width: number, color: Color): Stroke => ({ from: at, to: at, width, color });

export const viaStrokes = ({ at, diameter, hole }: Via, isFaulty: boolean): Stroke[] => [
  disc(at, diameter, isFaulty ? FAULTY : VIA),
  disc(at, hole, HOLE),
];

/** Shows where something is in the way. */
export const mistakeAt = (at: Vec2, perPixel: number): Stroke[] => crossAt(at, MARK_REACH * perPixel, 0, MARK);
