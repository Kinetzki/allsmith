import type { DisplayUnits } from "../../../shared/contract";
import { snapped } from "../../../shared/flat/grid";
import { aimAt, crossAt } from "../../../shared/flat/marks";
import type { Color, FlatTool, Spot, Words } from "../../../shared/flat/tool";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { formatLengthWithUnit } from "../../../shared/units/length";
import { caughtAt } from "../model/catches";

/** Where a distance begins and ends. As long as there is no end, the pointer is it. */
export interface Measuring {
  from?: Vec2;
  to?: Vec2;
}

const COLOR: Color = [255, 255, 255, 255];
/** From the middle of the mark at an end to its sides, in pixels. */
const MARK = 5;
/** Height of a capital letter, and how far the words stand from the end, in pixels. */
const WORDS = { size: 10, gap: 12 };

interface Ruler {
  grid: number;
  units: DisplayUnits;
  /** Those that catch a click. */
  places: Vec2[];
}

/** Tells the distance between two clicks. Nothing of it is saved (A783). */
export function measureTool({ from, to }: Measuring, become: (next: Measuring) => void, ruler: Ruler): FlatTool {
  const { grid, units, places } = ruler;
  /** Shift lets go of whatever would catch it. */
  const placeOf = (spot: Spot): Vec2 => {
    const { at, isStraight: isFree } = spot;
    return isFree ? at : (caughtAt(places, spot) ?? snapped(at, grid));
  };
  return {
    hint: from
      ? "Click where the distance ends."
      : "Click where the distance begins. With Shift, that is exactly where the pointer is.",
    look: (pointer) => {
      if (!pointer) return {};
      const next = placeOf(pointer);
      const { perPixel } = pointer;
      const aim = aimAt(next, perPixel, COLOR);
      if (!from) return { aim };
      const end = to ?? next;
      const marks = [from, ...(to ? [to] : [])].flatMap((place) => crossAt(place, MARK * perPixel, 0, COLOR));
      return {
        strokes: [{ from, to: end, width: 0, color: COLOR }, ...marks],
        words: [besideEnd(from, end, formatLengthWithUnit(distance2(from, end), units), perPixel)],
        aim,
        hint: `${told(from, end, units)}${to ? " The next click begins anew." : ""}`,
      };
    },
    press: (pointer, isSecond) => {
      if (isSecond) return;
      const place = placeOf(pointer);
      become(from && !to ? { from, to: place } : { from: place });
    },
    keys: from ? { Escape: () => become({}) } : {},
  };
}

function told(from: Vec2, to: Vec2, units: DisplayUnits): string {
  const [across, up] = [to[0] - from[0], to[1] - from[1]];
  const [whole, ...parts] = [distance2(from, to), Math.abs(across), Math.abs(up)].map((mm) => formatLengthWithUnit(mm, units));
  return `${whole}: ${parts[0]} across and ${parts[1]} ${up < 0 ? "down" : "up"}.`;
}

/** On the side where the line does not come from. */
function besideEnd(from: Vec2, [x, y]: Vec2, text: string, perPixel: number): Words {
  const isLeft = x < from[0];
  const gap = WORDS.gap * perPixel;
  return {
    text,
    at: [isLeft ? x - gap : x + gap, y],
    turn: isLeft ? 180 : 0,
    isAbove: false,
    size: WORDS.size * perPixel,
    color: COLOR,
  };
}
