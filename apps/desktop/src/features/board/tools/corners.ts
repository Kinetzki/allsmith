import { isSamePlace, snapped, sum } from "../../../shared/flat/grid";
import { aimAt } from "../../../shared/flat/marks";
import type { Answer, Color, FlatTool, Spot, Stroke } from "../../../shared/flat/tool";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";

/** So near to the first corner, in pixels, a click closes the figure. */
const REACH = 8;
/** What would close the figure is only hinted at. */
const FAINT = 110;

export interface Corners {
  corners: Vec2[];
}

export const noCorners = (): Corners => ({ corners: [] });

interface Drawing {
  grid: number;
  color: Color;
  /** Of the lines, in millimetres. Without it, they are as thin as the screen can show them. */
  width?: number;
  /** What to do before the first corner. */
  hint: string;
  /** What to say about the figure if it were closed like this. */
  warn?: ((corners: Vec2[]) => string | undefined) | undefined;
  /** The figure is complete, with three corners at least. */
  close(corners: Vec2[]): Answer;
  /** Takes a line that ends at its last corner. Without it, only a closed figure will do. */
  end?: (corners: Vec2[]) => Answer;
}

/** Sets corner after corner until the figure is closed, or the line ends. */
export function cornersTool(state: Corners, become: (next: Corners) => void, drawing: Drawing): FlatTool {
  const { corners } = state;
  const { grid, color, width = 0, hint, warn, close, end } = drawing;
  const pen: Pen = { color, width };
  const [first, last] = [corners[0], corners.at(-1)];
  const isComplete = corners.length >= 3;
  const nextAt = ({ at, isStraight }: Spot) => (last && isStraight ? straightFrom(last, at, grid) : snapped(at, grid));
  const isClosing = ({ at, perPixel }: Spot) =>
    isComplete && first !== undefined && distance2(at, first) <= REACH * perPixel;
  const finish = () => {
    if (end) return corners.length >= 2 ? end(corners) : undefined;
    return isComplete ? close(corners) : undefined;
  };
  const stepBack = () => become({ corners: corners.slice(0, -1) });

  return {
    hint: corners.length === 0 ? hint : hintFor(corners.length, end !== undefined),
    look: (pointer) => {
      const isEnd = pointer !== undefined && isClosing(pointer);
      const next = isEnd ? first : pointer && nextAt(pointer);
      return {
        strokes: sidesOf(corners, pen),
        aim: next && pointer ? [...waysTo(corners, next, pen, !end), ...aimAt(next, pointer.perPixel, color)] : [],
        hint: warn?.(next && !isEnd ? [...corners, next] : corners),
      };
    },
    press: (pointer, isSecond) => {
      // The first press of a double click has already set its corner.
      if (isSecond) return finish();
      if (isClosing(pointer)) return close(corners);
      const next = nextAt(pointer);
      if (!last || !isSamePlace(next, last)) become({ corners: [...corners, next] });
    },
    keys: corners.length > 0 ? { Enter: finish, Escape: stepBack, Backspace: stepBack } : {},
  };
}

function hintFor(count: number, canEnd: boolean): string {
  const back = "Escape takes the last corner back.";
  if (count < (canEnd ? 2 : 3)) return `Click the next corner. Shift keeps the line straight. ${back}`;
  if (!canEnd) return `Click the first corner, click twice or press Enter to close it. ${back}`;
  return `Click twice or press Enter to end the line${count < 3 ? "" : ", or click its first corner to close it"}. ${back}`;
}

/** What lines are drawn with. */
interface Pen {
  color: Color;
  width: number;
}

const sidesOf = (corners: Vec2[], { color, width }: Pen): Stroke[] =>
  corners.slice(1).map((to, index) => ({ from: corners[index] ?? to, to, width, color }));

/** From the last corner to the pointer, and from there back to the first one if the figure is to be closed. */
function waysTo(corners: Vec2[], next: Vec2, { color, width }: Pen, isClosed: boolean): Stroke[] {
  const [first, last] = [corners[0], corners.at(-1)];
  if (!first || !last) return [];
  const [red, green, blue] = color;
  const way: Stroke = { from: last, to: next, width, color };
  if (corners.length < 2 || !isClosed) return [way];
  return [way, { from: next, to: first, width, color: [red, green, blue, FAINT] }];
}

/** The nearest place to the right, upwards or at half of a right angle from there, by whole steps of the grid. */
export function straightFrom(from: Vec2, to: Vec2, grid: number): Vec2 {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const eighth = Math.round(Math.atan2(dy, dx) / (Math.PI / 4));
  const [x, y] = [Math.round(Math.cos((eighth * Math.PI) / 4)), Math.round(Math.sin((eighth * Math.PI) / 4))];
  const length = (dx * x + dy * y) / (x * x + y * y);
  const [step] = snapped([length, 0], grid);
  return sum(from, [step * x, step * y]);
}
