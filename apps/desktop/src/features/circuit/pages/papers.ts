import type { DisplayUnits, Size } from "../../../shared/contract";
import { formatLength, formatLengthWithUnit } from "../../../shared/units/length";

interface Paper {
  name: string;
  /** Upright, in millimetres. */
  size: Size;
}

export const PAPERS: Paper[] = [
  { name: "A5", size: [148, 210] },
  { name: "A4", size: [210, 297] },
  { name: "A3", size: [297, 420] },
  { name: "A2", size: [420, 594] },
  { name: "A1", size: [594, 841] },
  { name: "A0", size: [841, 1189] },
  { name: "Letter", size: [215.9, 279.4] },
];

export const isWide = ([width, height]: Size): boolean => width > height;
export const turned = ([width, height]: Size): Size => [height, width];
export const isSameSize = (a: Size, b: Size): boolean => a[0] === b[0] && a[1] === b[1];

export const paperOf = (size: Size): Paper | undefined =>
  PAPERS.find((paper) => isSameSize(paper.size, isWide(size) ? turned(size) : size));

/** Such as `A4, wide`, or its measures when it is no usual paper. */
export function sizeInWords(size: Size, units: DisplayUnits): string {
  const paper = paperOf(size);
  if (paper) return `${paper.name}, ${isWide(size) ? "wide" : "upright"}`;
  return `${formatLength(size[0], units)} × ${formatLengthWithUnit(size[1], units)}`;
}
