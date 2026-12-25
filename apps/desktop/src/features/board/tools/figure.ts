import { snapped } from "../../../shared/flat/grid";
import { aimAt } from "../../../shared/flat/marks";
import type { Answer, Color, FlatTool, Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { type Figure, figureBetween, strokesAround } from "../model/figures";
import { type Corners, noCorners } from "./corners";

interface Drawing {
  type: Figure["type"];
  grid: number;
  color: Color;
  /** Of the lines, in millimetres. */
  width: number;
  /** What there is to say besides, before the first click. */
  hint: string;
  finish(figure: Figure): Answer;
}

const HINTS: Record<Figure["type"], [first: string, second: string]> = {
  rectangle: ["Click the first corner of the rectangle.", "Click the opposite corner. Escape takes the first one back."],
  circle: ["Click the middle of the circle.", "Click how far the circle reaches. Escape takes the middle back."],
};

/** Draws rectangles and circles, with two clicks each. */
export function figureTool({ corners }: Corners, become: (next: Corners) => void, drawing: Drawing): FlatTool {
  const { type, grid, color, width, hint, finish } = drawing;
  const [from] = corners;
  const [first, second] = HINTS[type];
  const placeOf = ({ at }: Spot) => snapped(at, grid);
  const figureTo = (to: Vec2) => (from ? figureBetween(type, from, to) : undefined);
  return {
    hint: from ? second : first + hint,
    look: (pointer) => {
      if (!pointer) return {};
      const place = placeOf(pointer);
      const figure = figureTo(place);
      return { strokes: figure ? strokesAround(figure, width, color) : [], aim: aimAt(place, pointer.perPixel, color) };
    },
    press: (pointer, isSecond) => {
      const place = placeOf(pointer);
      if (!from) return isSecond ? undefined : become({ corners: [place] });
      const figure = figureTo(place);
      return figure && finish(figure);
    },
    keys: from ? { Escape: () => become(noCorners()) } : {},
  };
}
