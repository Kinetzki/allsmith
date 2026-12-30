import type { RenderedSheet, Sheet } from "../../../shared/contract";
import { trimmed, unitSymbol } from "../../../shared/units/length";
import { type FittedText, fitText, inOneLine } from "./fitText";

interface Paper {
  name: string;
  width: number;
  height: number;
}

export const PAPERS: Paper[] = [
  { name: "A4 portrait", width: 210, height: 297 },
  { name: "A4 landscape", width: 297, height: 210 },
  { name: "A3 landscape", width: 420, height: 297 },
  { name: "A2 landscape", width: 594, height: 420 },
  { name: "A1 landscape", width: 841, height: 594 },
  { name: "A0 landscape", width: 1189, height: 841 },
];

export const paperOf = ({ width, height }: Sheet): Paper | undefined =>
  PAPERS.find((paper) => paper.width === width && paper.height === height);

/** The ratios of ISO 5455, enlarging first. */
export const SCALES = [10, 5, 2, 1, 1 / 2, 1 / 5, 1 / 10, 1 / 20, 1 / 50, 1 / 100];

export const formatScale = (scale: number): string =>
  scale >= 1 ? `${trimmed(scale, 3)}:1` : `1:${trimmed(1 / scale, 3)}`;

/** Accepts `1:2`, `2:1` and plain numbers such as `0.5`. */
export function parseScale(text: string): number | undefined {
  const match = /^\s*(\d*\.?\d+)\s*(?::\s*(\d*\.?\d+))?\s*$/.exec(text);
  if (!match) return undefined;
  const scale = Number(match[1]) / Number(match[2] ?? 1);
  return Number.isFinite(scale) && scale > 0 ? scale : undefined;
}

interface TitleCell {
  x: number;
  y: number;
  width: number;
  height: number;
  label: string;
  value: FittedText;
}

interface SheetFrame {
  shrink: number;
  border: { x: number; y: number; width: number; height: number };
  block: { x: number; y: number; width: number; height: number };
  cells: TitleCell[];
}

const SMALLEST_FULL_SIDE = 210;
/** Space around the texts in a cell. */
export const CELL_PADDING = 1.5;
/** Where a value stands in its cell, as a share of the cell's height. The tails of the large title need more room. */
export const CELL_BASELINE = 0.15;

/** The border and title block at the places where PDF and DXF exports draw them. */
export function sheetFrame({
  sheet,
  title_block: title,
  units,
}: Pick<RenderedSheet, "sheet" | "title_block" | "units">): SheetFrame {
  const { width, height } = sheet;
  const shrink = Math.min(1, Math.min(width, height) / SMALLEST_FULL_SIDE);
  const block = { x: width - 190 * shrink, y: 10 * shrink, width: 180 * shrink, height: 36 * shrink };
  const cell = (x: number, y: number, w: number, h: number, label: string, value: string, size = 3.5): TitleCell => ({
    x: block.x + x * shrink,
    y: block.y + y * shrink,
    width: w * shrink,
    height: h * shrink,
    label,
    value: fitText(value, size * shrink, (w - 2 * CELL_PADDING) * shrink),
  });
  const tolerances = inOneLine(title.tolerances ?? "");
  return {
    shrink,
    border: { x: 20 * shrink, y: 10 * shrink, width: width - 30 * shrink, height: height - 20 * shrink },
    block,
    cells: [
      cell(0, 26, 60, 10, "Author", title.author),
      cell(60, 26, 40, 10, "Date", title.date),
      cell(100, 26, tolerances ? 45 : 80, 10, "Material", title.material),
      ...(tolerances ? [cell(145, 26, 35, 10, "General tolerance", tolerances)] : []),
      cell(0, 10, 130, 16, "Title", title.title, 5),
      cell(130, 10, 50, 16, "Projection", sheet.projection === "first" ? "First angle" : "Third angle", 1.8),
      cell(0, 0, 100, 10, "Number", title.number),
      cell(100, 0, 30, 10, "Revision", title.revision),
      cell(130, 0, 30, 10, "Scale", formatScale(sheet.scale)),
      cell(160, 0, 20, 10, "Units", unitSymbol(units)),
    ],
  };
}
