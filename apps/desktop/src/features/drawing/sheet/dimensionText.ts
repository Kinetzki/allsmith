import type { RenderedDimension, TextPiece } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { type FittedText, fitText } from "../model/fitText";

/** The measures of the exports, in millimetres. */
export const TEXT = 3.5;
const SMALL_TEXT = 2.5;
export const ROW_PITCH = 5.6;
const PIECE_GAP = 0.8;
const STACK_GAP = 1;

export interface PlacedText extends FittedText {
  /** The left end of the line that the letters stand on. */
  at: Vec2;
}

export const cornersOf = ({ at: [x, y], width, size }: PlacedText): Vec2[] => [[x, y], [x + width, y + size]];

interface PlacedPiece {
  width: number;
  /** Seen from the left end of the piece, in the middle of its height. */
  texts: PlacedText[];
}

const LOST: TextPiece[][] = [[{ type: "plain", text: "?" }]];

/** The texts of a dimension, each where the exports put it. */
export function textsOf({ outcome, text_at: [x, y] }: RenderedDimension): PlacedText[] {
  const rows = outcome.type === "value" ? outcome.rows : LOST;
  return rows.flatMap((row, index) => {
    const pieces = row.map(layOut);
    const level = y + ROW_PITCH * ((rows.length - 1) / 2 - index);
    const width = pieces.reduce((sum, piece) => sum + piece.width, PIECE_GAP * (row.length - 1));
    let left = x - width / 2;
    return pieces.flatMap((piece) => {
      const start = left;
      left += piece.width + PIECE_GAP;
      return piece.texts.map((text): PlacedText => ({ ...text, at: [start + text.at[0], level + text.at[1]] }));
    });
  });
}

const measured = (text: string, size: number) => fitText(text, size, Infinity);

function layOut(piece: TextPiece): PlacedPiece {
  if (piece.type === "plain") {
    const text = measured(piece.text, TEXT);
    return { width: text.width, texts: [{ ...text, at: [0, -TEXT / 2] }] };
  }
  const number = (text: string, level: number): PlacedText => ({ ...measured(text, SMALL_TEXT), at: [indentOf(text), level] });
  const texts = [number(piece.upper, STACK_GAP / 2), number(piece.lower, -STACK_GAP / 2 - SMALL_TEXT)];
  return { width: Math.max(...texts.map(({ at, width }) => at[0] + width)), texts };
}

/** A 0 has no sign, and stands at the digits of the other number. */
const indentOf = (number: string) => (/^[+−]/.test(number) ? 0 : measured("+", SMALL_TEXT).width);
