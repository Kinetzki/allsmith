import type { BoardDrawing, BoardText, Shape, TextStyle } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { newId } from "../../../shared/model/ids";

/** Height of a capital letter in a new text, in millimetres. */
export const LETTERS = 1;
/** Of the lines of a new drawing, in millimetres. */
export const LINE = 0.1;

const STYLE: TextStyle = { size: [LETTERS, LETTERS], pen: 0.15, italic: false, horizontal: "center", vertical: "center" };

export const newText = (layer: string, text: string, at: Vec2, angle: number): BoardText => ({
  id: newId(),
  text: { layer, text, place: { at, angle, style: STYLE, hidden: false } },
});

export const newDrawing = (layer: string, shape: Shape): BoardDrawing => ({
  id: newId(),
  drawing: { layer, shape, width: LINE, filled: false },
  net: null,
});

/** What lies there is seen from behind. */
export const isOnBack = (layer: string): boolean => layer.startsWith("B.");
