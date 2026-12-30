import {
  type HoleDepth,
  type HoleStyle,
  type HoleTop,
  type NeededPart,
  type ScrewFit,
  type ScrewHole,
  screws,
} from "../contract";

/** What says of a hole for which screw it is. */
export interface HoleNumbers {
  diameter: number | undefined;
  depth: HoleDepth;
  style: HoleStyle;
  thread: string | null;
}

const { holes } = screws;

/** Numbers that differ by less are the same. */
const SAME = 1e-6;

export const screwSizes: string[] = [...new Set(holes.map(({ size }) => size))];

export const hasFit = (size: string, fit: ScrewFit): boolean => holes.some((hole) => hole.size === size && hole.fit === fit);

/** Nothing where the table has no such hole. */
export const holeFor = (size: string, fit: ScrewFit, head: HoleStyle["type"]): ScrewHole | undefined =>
  holes.find((hole) => hole.size === size && hole.fit === fit && hole.style.type === head);

const isSame = (a: number, b: number | undefined) => Math.abs(a - (b ?? Number.NaN)) < SAME;

function isSameTop(top: HoleTop, style: HoleStyle): boolean {
  if (top.type === "counterbore" && style.type === "counterbore") {
    return isSame(top.diameter, style.diameter) && isSame(top.depth, style.depth);
  }
  if (top.type === "countersink" && style.type === "countersink") {
    return isSame(top.diameter, style.diameter) && isSame(top.angle, style.angle);
  }
  return top.type === style.type;
}

const isLike = (hole: ScrewHole, { diameter, style, thread }: HoleNumbers): boolean =>
  isSame(hole.diameter, diameter) && isSameTop(hole.style, style) && hole.thread === thread;

/** Whether a hole has the depth that the table gives this one. It gives one to holes for inserts only. */
export const hasDepthOf = (hole: ScrewHole, { depth }: HoleNumbers): boolean =>
  hole.depth !== null && depth.type === "blind" && isSame(hole.depth, depth.depth);

/**
 * The hole of the table that has these numbers. An insert is known by the depth too, and a thread by its note. Without
 * them a hole of the same width can be for anything.
 */
export const recognized = (numbers: HoleNumbers): ScrewHole | undefined =>
  holes.find((hole) => isLike(hole, numbers) && hasDepthOf(hole, numbers)) ??
  holes.find((hole) => isLike(hole, numbers) && hole.depth === null);

/** The same for a hole that is known to be for this screw, however deep it is. */
export const stillFor = (size: string, fit: ScrewFit, numbers: HoleNumbers): ScrewHole | undefined =>
  holes.find((hole) => hole.size === size && hole.fit === fit && isLike(hole, numbers));

/** As it is called in a project, such as "Cap screw M3 × 10 (ISO 4762)". */
export function standardPartName({ kind, size, length }: Omit<NeededPart, "count">): string {
  const { title = kind, norm = null } = screws.parts.find((part) => part.kind === kind) ?? {};
  return `${title} ${size}${length === null ? "" : ` × ${length}`}${norm === null ? "" : ` (${norm})`}`;
}
