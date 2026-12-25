import { describe, expect, it } from "vitest";

import type { Shape } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { edgeOf, withCutouts } from "./edge";
import { loopsIn } from "./loops";

const line = (from: Vec2, to: Vec2): Shape => ({ type: "lines", points: [from, to] });
const circle = (center: Vec2, radius = 1): Shape => ({ type: "circle", center, radius });

/** Four sides in no order, one of them drawn the other way, with a gap that is small enough to be none. */
const SIDES = [line([0, 0], [40, 0]), line([0, 30], [40, 30]), line([40, 0], [40, 30.005]), line([0, 0], [0, 30])];
const SLOT = [line([10, 10], [14, 10]), { type: "arc", start: [14, 10], middle: [15, 11], end: [14, 12] } as Shape, line([14, 12], [10, 12]), line([10, 12], [10, 10])];
const RECTANGLE: Shape = { type: "rectangle", from: [0, 0], to: [20, 20] };
const corners: Vec2[] = [[0, 0], [20, 0], [20, 20], [0, 20]];

describe("the edge of a board", () => {
  it("is put together from pieces that meet at their ends", () => {
    expect(loopsIn([...SIDES, ...SLOT, circle([30, 20])]).map((loop) => loop.length)).toEqual([4, 4, 1]);
    expect(loopsIn([line([0, 0], [1, 0]), line([1.02, 0], [2, 0])])).toHaveLength(2);
  });

  it("is the largest loop, and the others are cut out of it", () => {
    const edge = edgeOf({ type: "own", shapes: [circle([30, 20]), ...SLOT, ...SIDES] });
    expect(edge?.extent).toEqual({ min: [0, 0], max: [40, 30.005] });
    expect(edge?.cutouts.map(({ shapes }) => shapes)).toEqual([SLOT, [circle([30, 20])]]);
    expect(edgeOf({ type: "none" })).toBeUndefined();
  });

  it("keeps what is cut out when another edge takes its place, as far as it lies inside", () => {
    const before = { type: "own" as const, shapes: [...SIDES, ...SLOT, circle([30, 20]), circle([19.5, 5])] };
    expect(withCutouts([RECTANGLE], corners, before)).toEqual({
      outline: { type: "own", shapes: [RECTANGLE, ...SLOT] },
      kept: 1,
      lost: 2,
    });
    expect(withCutouts([RECTANGLE], corners, { type: "none" })).toMatchObject({ kept: 0, lost: 0 });
  });

  it("knows the inside of a shape that is not a rectangle", () => {
    const angle: Vec2[] = [[0, 0], [20, 0], [20, 5], [5, 5], [5, 20], [0, 20]];
    const before = { type: "own" as const, shapes: [...SIDES, circle([2.5, 15]), circle([15, 15])] };
    const { outline } = withCutouts([{ type: "polygon", points: angle }], angle, before);
    expect(outline).toEqual({ type: "own", shapes: [{ type: "polygon", points: angle }, circle([2.5, 15])] });
  });
});
