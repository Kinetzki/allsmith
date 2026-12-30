import font from "./exportFont.json";

/** One line of text, measured in millimetres on the paper. */
export interface FittedText {
  text: string;
  /** Height of a capital. */
  size: number;
  width: number;
}

/** Text gets no smaller than this part of its intended size to make it fit. */
const SMALLEST = 0.6;
const ELLIPSIS = "…";

const ADVANCES = new Map(
  Object.entries(font.advances).flatMap(([first, advances]) =>
    advances.map((advance, index) => [Number(first) + index, advance] as const),
  ),
);

/** Signs that the font lacks. The exports draw these in their place, which look the same. */
const TWINS: Record<string, string> = { "⌴": "⊔", "⌵": "∨" };

const advanceOf = (character: string) =>
  ADVANCES.get((TWINS[character] ?? character).codePointAt(0) ?? 0) ?? font.missing;

/** Joins the lines of a text and drops signs that have no picture. */
export const inOneLine = (text: string) => text.split(/[\p{Cc}\u2028\u2029]/u).filter(Boolean).join(" ").trim();

/** Fits a text into `room` the way PDF and DXF exports do, by the widths of their font. */
export function fitText(value: string, size: number, room: number): FittedText {
  const text = inOneLine(value);
  const characters = [...text];
  const sum = characters.reduce((total, character) => total + advanceOf(character), 0);
  const natural = (sum * size) / font.capital;
  if (natural <= room) return { text, size, width: natural };
  if (natural * SMALLEST <= room) return { text, size: (size * room) / natural, width: room };

  const smallest = size * SMALLEST;
  const available = (room * font.capital) / smallest;
  let [kept, length] = ["", advanceOf(ELLIPSIS)];
  for (const character of characters) {
    if (length + advanceOf(character) > available) break;
    kept += character;
    length += advanceOf(character);
  }
  return { text: kept + ELLIPSIS, size: smallest, width: (length * smallest) / font.capital };
}
