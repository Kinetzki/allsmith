import type { Vec2 } from "../../../shared/geometry/vector";

/** The app keeps places in whole nanometres. */
const NANOMETRES = 1e6;

/** A side of an outline that is not level, and whether it leads up or down. */
interface Side {
  low: Vec2;
  high: Vec2;
  turn: 1 | -1;
}

/** A side within a strip, by where it enters it at the bottom and leaves it at the top. */
interface Passage {
  ends: Vec2;
  turn: number;
}

/**
 * Whether an outline encircles anything twice, or some of it the other way round. The app fills no such area. An
 * outline that only touches itself is none.
 *
 * Between the heights of two corners that follow each other, all sides are straight. Two of them that cross there have
 * another order at the top of this strip than at its bottom, so that it is enough to look at both.
 */
export function crossesItself(outline: Vec2[]): boolean {
  const corners = outline.map(([x, y]): Vec2 => [Math.round(x * NANOMETRES), Math.round(y * NANOMETRES)]);
  const sides = sidesOf(corners);
  const heights = [...new Set(corners.map(([, y]) => y))].toSorted((a, b) => a - b);
  let [least, most] = [0, 0];
  heights.slice(1).forEach((top, index) => {
    const bottom = heights[index] ?? top;
    const strip = sides
      .filter(({ low, high }) => low[1] <= bottom && high[1] >= top)
      .map((side): Passage => ({ ends: [across(side, bottom), across(side, top)], turn: side.turn }));
    for (const times of [...timesEncircled(strip, 0, 1), ...timesEncircled(strip, 1, 0)]) {
      least = Math.min(least, times);
      most = Math.max(most, times);
    }
  });
  return most - least > 1;
}

/** The app takes such an area, but fills it with nothing. */
export const warnOfCrossing = (outline: Vec2[]): string | undefined =>
  crossesItself(outline) ? "The outline crosses itself. Like this the area stays empty." : undefined;

const sidesOf = (corners: Vec2[]): Side[] =>
  corners.flatMap((from, index): Side[] => {
    const to = corners[(index + 1) % corners.length] ?? from;
    if (from[1] === to[1]) return [];
    return [from[1] < to[1] ? { low: from, high: to, turn: 1 } : { low: to, high: from, turn: -1 }];
  });

function across({ low, high }: Side, height: number): number {
  if (height === high[1]) return high[0];
  return low[0] + ((height - low[1]) / (high[1] - low[1])) * (high[0] - low[0]);
}

/** How often each place between two sides is encircled, from left to right along one end of a strip. */
function timesEncircled(strip: Passage[], end: 0 | 1, other: 0 | 1): number[] {
  const sorted = strip.toSorted((a, b) => a.ends[end] - b.ends[end] || a.ends[other] - b.ends[other]);
  let times = 0;
  return sorted.flatMap(({ ends, turn }, index) => {
    times += turn;
    const next = sorted[index + 1];
    // Sides that lie on each other have nothing between them, whichever comes first.
    const isApart = next && (next.ends[0] - ends[0] > 1 || next.ends[1] - ends[1] > 1);
    return isApart ? times : [];
  });
}
