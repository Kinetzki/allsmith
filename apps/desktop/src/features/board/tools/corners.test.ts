import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FlatTool, Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { type Corners, cornersTool, noCorners, straightFrom } from "./corners";

let state: Corners;
const close = vi.fn(() => Promise.resolve(undefined));

const tool = (): FlatTool =>
  cornersTool(state, (next) => (state = next), { grid: 1, color: [1, 2, 3, 255], hint: "Click the first corner.", close });
const at = (x: number, y: number, isStraight = false): Spot => ({ at: [x, y], item: undefined, perPixel: 0.1, isStraight });
const click = (x: number, y: number, isStraight?: boolean) => void tool().press?.(at(x, y, isStraight), false);
const set = (...corners: Vec2[]) => (state = { corners });
const press = (key: string) => void tool().keys?.[key]?.(undefined);
const lines = (pointer: Spot) => {
  const { strokes = [], aim = [] } = tool().look(pointer);
  return { fixed: strokes.map(({ from, to }) => [from, to]), moving: aim.slice(0, -4).map(({ from, to }) => [from, to]) };
};

beforeEach(() => {
  state = noCorners();
  close.mockClear();
});

describe("the tool that sets corners", () => {
  it("sets them on the grid, and none twice in a row", () => {
    click(0.2, 0.4);
    click(9.7, 0.1);
    click(10.1, -0.3);
    click(10, 7.6);
    expect(state.corners).toEqual([[0, 0], [10, 0], [10, 8]]);
  });

  it.each([
    ["a click near the first corner", () => click(0.7, 0.2)],
    ["the second press of a double click", () => void tool().press?.(at(10, 8), true)],
    ["Enter", () => press("Enter")],
  ])("closes the figure with %s", (_, finish) => {
    set([0, 0], [10, 0], [10, 8]);
    finish();
    expect(close.mock.calls).toEqual([[[[0, 0], [10, 0], [10, 8]]]]);
  });

  it("closes nothing with fewer than three corners", () => {
    set([0, 0], [10, 0]);
    press("Enter");
    void tool().press?.(at(10, 0), true);
    click(0.7, 0.2);
    expect(close).not.toHaveBeenCalled();
    expect(state.corners).toEqual([[0, 0], [10, 0], [1, 0]]);
  });

  it("does not begin anew with the second press of the double click that closed it", () => {
    void tool().press?.(at(0, 0), true);
    expect(state.corners).toEqual([]);
  });

  it.each(["Escape", "Backspace"])("goes back by one corner with %s, and knows the key only as long as there is one", (key) => {
    set([0, 0], [10, 0]);
    press(key);
    expect(state.corners).toEqual([[0, 0]]);
    press(key);
    expect(state.corners).toEqual([]);
    expect(tool().keys).toEqual({});
  });

  it("shows the sides that are set, the way to the pointer, and the one that would close it", () => {
    expect(lines(at(3.2, 4))).toEqual({ fixed: [], moving: [] });
    set([0, 0]);
    expect(lines(at(3.2, 4))).toEqual({ fixed: [], moving: [[[0, 0], [3, 4]]] });
    set([0, 0], [10, 0], [10, 8]);
    expect(lines(at(3.2, 9))).toEqual({
      fixed: [[[0, 0], [10, 0]], [[10, 0], [10, 8]]],
      moving: [[[10, 8], [3, 9]], [[3, 9], [0, 0]]],
    });
  });

  it("says what to do next", () => {
    expect(tool().hint).toBe("Click the first corner.");
    set([0, 0]);
    expect(tool().hint).toMatch(/^Click the next corner/);
    set([0, 0], [1, 0], [1, 1]);
    expect(tool().hint).toMatch(/^Click the first corner, click twice or press Enter/);
  });

  it("warns of the figure as it would be if it were closed at the pointer", () => {
    const warn = vi.fn((corners: Vec2[]) => `${corners.length} corners`);
    const warning = { grid: 1, color: [1, 2, 3, 255], hint: "", close, warn } as const;
    const looking = cornersTool({ corners: [[0, 0], [10, 0], [10, 8]] }, vi.fn(), warning);
    expect(looking.look(at(3.2, 9)).hint).toBe("4 corners");
    expect(warn).toHaveBeenLastCalledWith([[0, 0], [10, 0], [10, 8], [3, 9]]);
    // A click there closes it.
    expect(looking.look(at(0.2, 0.3)).hint).toBe("3 corners");
    expect(looking.look(undefined).hint).toBe("3 corners");
    expect(tool().look(at(3, 9)).hint).toBeUndefined();
  });

  it.each<[string, Vec2, Vec2]>([
    ["to the right", [9.6, 2], [10, 1]],
    ["upwards", [2, 8.3], [1, 8]],
    ["to the left", [-6, 0], [-6, 1]],
    ["to the upper right", [7, 6], [7, 7]],
    ["to the lower right", [5, -2], [5, -3]],
  ])("keeps a line straight with Shift %s", (_, pointer, corner) => {
    expect(straightFrom([1, 1], pointer, 1)).toEqual(corner);
    set([1, 1]);
    click(...pointer, true);
    expect(state.corners).toEqual([[1, 1], corner]);
  });
});
