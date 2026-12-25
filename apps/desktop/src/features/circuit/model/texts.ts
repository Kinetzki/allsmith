import type { PageText } from "../../../shared/contract";

/** With letters of this height. Their width and the pen grow along, so that the text looks the same. */
export function resized({ place, ...rest }: PageText, height: number): PageText {
  const { style } = place;
  const [width, old] = style.size;
  const factor = height / old;
  return { ...rest, place: { ...place, style: { ...style, size: [width * factor, height], pen: style.pen * factor } } };
}
