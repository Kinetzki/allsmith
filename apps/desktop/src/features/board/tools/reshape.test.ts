import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FlatTool, Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { session } from "../../../shared/state/session";
import { type ReshapeActions, type Reshaping, reshapingTool, type Shaped, withCorners } from "./reshape";

const OUTLINE: Vec2[] = [[0, 0], [20, 0], [20, 20], [0, 20]];
const CUTOUT: Vec2[] = [[8, 8], [11, 8], [8, 11]];
const area: Shaped = { item: "area:1", rings: [OUTLINE, CUTOUT], isCopper: true };

const base = {
  look: vi.fn(() => ({ hovered: "pad" })),
  grab: vi.fn(),
  keys: { Delete: vi.fn(() => undefined), m: vi.fn() },
};
const change = vi.fn<ReshapeActions["change"]>(() => Promise.resolve(1));
const refuse = vi.fn();
const actions: ReshapeActions = { grid: 1, change, refuse };
let state: Reshaping | undefined;

/** A pixel is 0.1 mm, so that a corner is held up to 0.8 mm away and a side needs 4 mm for one more. */
const at = (x: number, y: number): Spot => ({ at: [x, y], item: undefined, perPixel: 0.1 });
const tool = (): FlatTool =>
  state ? reshapingTool(state, () => (state = undefined), actions) : withCorners(base, area, (next) => (state = next), actions);
const drag = (from: Vec2, to: Vec2) => {
  tool().grab?.(at(...from));
  return tool().drop?.(at(...to));
};

beforeEach(() => {
  state = undefined;
  vi.clearAllMocks();
  session.set({ pending: 0 });
});

const CROSSED = "The outline crosses itself. Like this a part of the area stays empty.";

describe("the corners of a selected area", () => {
  it.each<[string, Vec2, Vec2, number, Vec2[], string]>([
    ["a corner", [20.5, 0.3], [25.2, 1], 0, [[0, 0], [25, 1], [20, 20], [0, 20]], "Move corner"],
    ["the first corner", [0, 0], [-3, -4], 0, [[-3, -4], [20, 0], [20, 20], [0, 20]], "Move corner"],
    ["the middle of a side", [10, 0.5], [10, -5], 0, [[0, 0], [10, -5], [20, 0], [20, 20], [0, 20]], "Add corner"],
    ["the middle of the last side", [0, 10], [-5, 10], 0, [...OUTLINE, [-5, 10]], "Add corner"],
    ["a corner of a cut-out", [11, 8], [12, 8], 1, [[8, 8], [12, 8], [8, 11]], "Move corner"],
  ])("follow a drag of %s", (_, from, to, ring, corners, label) => {
    void drag(from, to);
    expect(change.mock.calls.map(([corner, ...rest]) => [corner.item, corner.ring, ...rest])).toEqual([
      ["area:1", ring, corners, label],
    ]);
    expect(state).toBeUndefined();
  });

  it("shows the two sides that change, and leaves everything as it is when the corner lies where it was", () => {
    tool().grab?.(at(20, 0));
    const { strokes = [] } = tool().look(at(22.2, 3));
    expect(strokes.map(({ from, to }) => [from, to])).toEqual([[[0, 0], [22, 3]], [[20, 20], [22, 3]]]);
    expect(tool().drop?.(at(20.3, 0.2))).toBeUndefined();
    expect([change.mock.calls, state]).toEqual([[], undefined]);
  });

  it("are left alone by a drag from elsewhere, and by one from the middle of a short side", () => {
    tool().grab?.(at(5, 5));
    tool().grab?.(at(9.5, 8));
    expect([base.grab.mock.calls.length, state]).toEqual([2, undefined]);
  });

  it("can be told apart: small ones, faint ones on the sides, and the one under the pointer larger", () => {
    const { aim = [], hovered } = tool().look(at(20, 0.2));
    // Each is a square: four corners and four sides of the outline, three corners and one side of the cut-out.
    expect(aim).toHaveLength(4 * (8 + 4));
    const widths = aim.filter((_, index) => index % 4 === 0).map(({ from, to }) => Number((to[0] - from[0]).toFixed(3)));
    expect(widths.filter((width) => width === 1.2)).toHaveLength(1);
    expect(new Set(aim.map(({ color }) => color[3]))).toEqual(new Set([255, 120]));
    expect(hovered).toBeUndefined();
    expect(tool().look(at(5, 5)).hovered).toBe("pad");
  });

  it("go away with Delete under the pointer, or while they are dragged", () => {
    void tool().keys?.Delete?.(at(20, 20));
    tool().grab?.(at(0, 0));
    void tool().keys?.Delete?.(at(3, 3));
    expect(change.mock.calls.map(([, corners, label]) => [corners, label])).toEqual([
      [[[0, 0], [20, 0], [0, 20]], "Remove corner"],
      [[[20, 0], [20, 20], [0, 20]], "Remove corner"],
    ]);
    expect([state, base.keys.Delete.mock.calls]).toEqual([undefined, []]);
  });

  it("stay when only three are left", () => {
    void tool().keys?.Delete?.(at(8, 11));
    expect(change).not.toHaveBeenCalled();
    expect(refuse.mock.calls).toEqual([["An area keeps at least three corners."]]);
  });

  it("leave Delete to the whole area elsewhere", () => {
    void tool().keys?.Delete?.(at(5, 5));
    void tool().keys?.Delete?.(at(10, 0));
    void tool().keys?.Delete?.(undefined);
    expect([base.keys.Delete.mock.calls.length, change.mock.calls]).toEqual([3, []]);
  });

  it("say so while the outline of a copper area crosses itself, which is not refused", () => {
    tool().grab?.(at(20, 0));
    expect([tool().look(at(25, 0)).hint, tool().look(at(10, 25)).hint]).toEqual([undefined, CROSSED]);
    void tool().drop?.(at(10, 25));
    expect(change).toHaveBeenCalledOnce();
  });

  it("say nothing about a cut-out or a keep-out that crosses itself, because they do their work all the same", () => {
    tool().grab?.(at(8, 8));
    expect(tool().look(at(10, 10)).hint).toBeUndefined();
    const keepout = withCorners(base, { ...area, isCopper: false }, (next) => (state = next), actions);
    keepout.grab?.(at(20, 0));
    expect(tool().look(at(10, 25)).hint).toBeUndefined();
  });

  it("tell of a selected area that crosses itself already", () => {
    const hintOf = (outline: Vec2[]) => withCorners(base, { ...area, rings: [outline] }, vi.fn(), actions).hint;
    expect(hintOf(OUTLINE)).toMatch(/^Drag a corner/);
    expect(hintOf([[0, 0], [20, 20], [20, 0], [0, 20]])).toBe(CROSSED);
  });

  it.each(["Escape", "Delete"])("can be let go of with %s when a new one was begun", (key) => {
    tool().grab?.(at(10, 0));
    void tool().keys?.[key]?.(at(10, 5));
    expect([state, change.mock.calls]).toEqual([undefined, []]);
  });

  it("wait until the last change is done", () => {
    session.set({ pending: 1 });
    tool().grab?.(at(0, 0));
    void tool().keys?.Delete?.(at(20, 20));
    expect([state, change.mock.calls, base.grab.mock.calls]).toEqual([undefined, [], []]);
  });
});
