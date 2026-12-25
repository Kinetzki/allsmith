import { isSamePlace } from "../../../shared/flat/grid";
import { aimAt } from "../../../shared/flat/marks";
import type { Answer, FlatTool } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { endAt } from "../model/connections";
import { WIRE, wireThrough } from "../model/looks";
import { legs, straightened } from "../model/path";
import type { ToolContext } from "./context";

export interface Wiring {
  /** Where the wire began and where it bends. Nothing before the first click. */
  corners: Vec2[];
  /** Whether it leaves its last corner upwards or downwards, and only then to the side. */
  isUprightFirst: boolean;
}

export const NO_WIRE: Wiring = { corners: [], isUprightFirst: false };

/** Draws wires from click to click. One is done when it meets something that it connects with. */
export function wireTool({ corners, isUprightFirst }: Wiring, { open, become, send }: ToolContext<Wiring>): FlatTool {
  const last = corners.at(-1);
  const upTo = (place: Vec2): Vec2[] => (last ? [...corners, ...legs(last, place, isUprightFirst)] : [place]);
  const putAway = () => become({ corners: [], isUprightFirst });

  const finish = (points: Vec2[]): Answer | void => {
    putAway();
    const wire = straightened(points);
    if (wire.length > 1) return send([{ type: "add_wires", page: open.page.id, wires: [wire] }], "Draw wire");
  };
  const flip = () => become({ corners, isUprightFirst: !isUprightFirst });

  return {
    hint: last ? "Click a pin or a wire to end it. / bends it the other way." : "Click where the wire begins.",
    look: (pointer) => {
      if (!pointer) return { strokes: wireThrough(corners) };
      const { at, item } = endAt(open, pointer);
      return { hovered: item, strokes: wireThrough(upTo(at)), aim: aimAt(at, pointer.perPixel, WIRE) };
    },
    press: (pointer, isSecond) => {
      const { at, item } = endAt(open, pointer);
      if (last && (isSecond || isSamePlace(at, last))) return finish(corners);
      if (last && item) return finish(upTo(at));
      if (!isSecond) become({ corners: upTo(at), isUprightFirst });
    },
    keys: {
      ...(last && {
        Enter: (pointer) => finish(pointer ? upTo(endAt(open, pointer).at) : corners),
        Escape: putAway,
      }),
      "/": flip,
      // On many keyboards the slash needs Shift.
      "shift+/": flip,
    },
  };
}
