import { describe, expect, it } from "vitest";

import type { Turn } from "../contract";
import type { Vec2 } from "../geometry/vector";
import { type Box, boxAround, isCrossing, isInside, isTouching } from "./box";
import { difference, snapped, sum } from "./grid";
import { between, directionOf, flipped, type Hold, heldAround, turnedOn, turnOf, UPRIGHT } from "./hold";
import { rectangleOf, rectangleStrokes } from "./rectangle";

describe("the grid", () => {
  it.each<[Vec2, Vec2]>([
    [[0, 0], [0, 0]],
    [[1.2, 0.6], [1.27, 0]],
    [[0.64, -0.64], [1.27, -1.27]],
    [[-0.3, -0.3], [0, 0]],
    [[105.3, 104.01], [105.41, 104.14]],
  ])("has the point nearest to %j at %j", (place, expected) => {
    expect(snapped(place, 1.27)).toEqual(expected);
  });

  it("keeps places in whole nanometres", () => {
    expect(sum([0.1, 0.7], [0.2, 0.1])).toEqual([0.3, 0.8]);
    expect(difference([0.3, 1], [0.1, 1])).toEqual([0.2, 0]);
  });
});

describe("something that is held", () => {
  // The project turns counterclockwise first and mirrors then, the renderer mirrors first. Where (3, 1) comes to lie
  // is counted by hand from the project's order.
  it.each<[turn: Turn, mirrored: boolean, degrees: Turn, corner: Vec2]>([
    [0, false, 0, [3, 1]],
    [90, false, 90, [-1, 3]],
    [180, false, 180, [-3, -1]],
    [270, false, 270, [1, -3]],
    [0, true, 0, [-3, 1]],
    [90, true, 270, [1, 3]],
    [180, true, 180, [3, -1]],
    [270, true, 90, [-1, -3]],
  ])("turned by %i in the project, mirrored: %s, has %i degrees for the renderer", (turn, mirrored, degrees, corner) => {
    const hold: Hold = { degrees, mirrored };
    const [x, y] = corner;
    expect(turnOf(hold)).toBe(turn);
    expect(heldAround(hold, [0, 0], [3, 1])).toEqual(corner);
    expect(heldAround(hold, [10, 20], [13, 21])).toEqual([10 + x, 20 + y]);

    const further = turnedOn(hold);
    expect(heldAround(further, [0, 0], [3, 1])).toEqual([-y, x]);
    expect([turnOf(further), further.mirrored]).toEqual([(turn + (mirrored ? 270 : 90)) % 360, mirrored]);

    const other = flipped(hold);
    expect(heldAround(other, [0, 0], [3, 1])).toEqual([-x, y]);
    expect([turnOf(other), other.mirrored]).toEqual([turn, !mirrored]);
  });

  it("can go from any way to any other", () => {
    const holds = ([0, 90, 180, 270] as const).flatMap((degrees) => [false, true].map((mirrored): Hold => ({ degrees, mirrored })));
    for (const from of holds) {
      for (const to of holds) {
        const held = heldAround(from, [0, 0], [3, 1]);
        expect(heldAround(between(from, to), [0, 0], held)).toEqual(heldAround(to, [0, 0], [3, 1]));
      }
    }
  });

  it("lets words run the other way when it is mirrored, but never backwards", () => {
    const left = turnedOn(UPRIGHT);
    expect([UPRIGHT, left, flipped(UPRIGHT), flipped(left)].map(directionOf)).toEqual([0, 90, 180, 90]);
  });
});

describe("a box", () => {
  const BOX: Box = { min: [0, 0], max: [10, 5] };

  it("goes around all points, and around none there is none", () => {
    expect(boxAround([[3, 4], [-1, 9], [2, -2]])).toEqual({ min: [-1, -2], max: [3, 9] });
    expect(boxAround([])).toBeUndefined();
  });

  it.each<[string, Box, boolean, boolean]>([
    ["within it", { min: [1, 1], max: [9, 4] }, true, true],
    ["just as large", BOX, true, true],
    ["half in it", { min: [8, 1], max: [12, 4] }, false, true],
    ["around it", { min: [-1, -1], max: [11, 6] }, false, true],
    ["beside it", { min: [11, 1], max: [12, 4] }, false, false],
    ["above it", { min: [1, 6], max: [9, 7] }, false, false],
  ])("knows another one %s", (_, other, inside, touching) => {
    expect([isInside(other, BOX), isTouching(other, BOX)]).toEqual([inside, touching]);
  });

  it.each<[string, Vec2, Vec2, boolean]>([
    ["ends in it", [5, 2], [20, 2], true],
    ["passes through", [-5, 2], [20, 2], true],
    ["lies in it", [1, 1], [2, 2], true],
    ["passes a corner at a slant", [-2, 4], [2, 8], false],
    ["cuts a corner at a slant", [-2, 1], [4, 7], true],
    ["passes above", [-5, 6], [20, 6], false],
    ["ends before it", [-5, 2], [-1, 2], false],
    ["is only a point beside it", [11, 2], [11, 2], false],
  ])("knows a line that %s", (_, from, to, expected) => {
    expect(isCrossing(from, to, BOX)).toBe(expected);
    expect(isCrossing(to, from, BOX)).toBe(expected);
  });
});

describe("the rectangle for selecting", () => {
  const lengthOf = ({ from, to }: { from: Vec2; to: Vec2 }) => Math.hypot(to[0] - from[0], to[1] - from[1]);

  it("takes only what is in it from left to right, and is drawn with four lines", () => {
    const rectangle = rectangleOf([10, 20], [30, 5]);
    expect(rectangle).toEqual({ box: { min: [10, 5], max: [30, 20] }, isTouching: false });
    const strokes = rectangleStrokes(rectangle, 0.2);
    expect(strokes.map(({ from, to }) => [from, to])).toEqual([
      [[10, 5], [30, 5]],
      [[30, 5], [30, 20]],
      [[30, 20], [10, 20]],
      [[10, 20], [10, 5]],
    ]);
  });

  it("takes what it touches from right to left, and is dashed", () => {
    const rectangle = rectangleOf([30, 5], [10, 20]);
    expect(rectangle).toEqual({ box: { min: [10, 5], max: [30, 20] }, isTouching: true });
    const strokes = rectangleStrokes(rectangle, 0.2);
    // 6 pixels are 1.2 mm: 17 pieces fit on 20 mm, 13 on 15 mm, and every other one is drawn.
    expect(strokes).toHaveLength(9 + 7 + 9 + 7);
    expect(lengthOf(strokes[0] ?? { from: [0, 0], to: [0, 0] })).toBeCloseTo(20 / 17);
  });

  it("does not fall into countless dashes when one looks closely", () => {
    expect(rectangleStrokes(rectangleOf([300, 0], [0, 200]), 0.0001).length).toBeLessThan(500);
    expect(rectangleStrokes(rectangleOf([1, 1], [1, 1]), 0.2)).toHaveLength(4);
  });
});
