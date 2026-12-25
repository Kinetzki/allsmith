import { beforeEach, describe, expect, it, vi } from "vitest";

import { footprint } from "../../../../test/support/electronics";
import { UPRIGHT } from "../../../shared/flat/hold";
import type { FlatTool, Spot } from "../../../shared/flat/tool";
import type { Stand } from "../model/standing";
import { type ChosenFootprint, footprintTool, NO_FOOTPRINT, type PlacingFootprint } from "./footprint";

const HOLE: ChosenFootprint = { name: "MountingHole:MountingHole_3.2mm_M3", footprint: footprint("", "MountingHole_3.2mm_M3", [], []) };
const PICTURE = new Uint8Array([1]);
const place = vi.fn((_chosen: ChosenFootprint, _stand: Stand) => Promise.resolve(1));
const at = (x: number, y: number): Spot => ({ at: [x, y], item: undefined, perPixel: 0.1 });
let state: PlacingFootprint;

const tool = (picture?: Uint8Array): FlatTool =>
  footprintTool(state, { grid: 0.5 }, (next) => (state = next), place, picture);
const press = (...keys: string[]) => {
  for (const key of keys) void tool().keys?.[key]?.(undefined);
};

beforeEach(() => {
  state = { chosen: HOLE, hold: UPRIGHT };
  vi.clearAllMocks();
});

describe("the tool for footprints that belong to no component", () => {
  it("does nothing until one is chosen", () => {
    state = NO_FOOTPRINT;
    void tool().press?.(at(1, 1), false);
    expect([place.mock.calls, tool().hint, tool().keys]).toEqual([[], "Choose a footprint.", undefined]);
  });

  // On the back, a footprint is seen from behind, and its angle is counted from the other end.
  it.each<[string[], number, Stand["side"]]>([
    [[], 0, "front"],
    [["r"], 90, "front"],
    [["r", "r", "r"], 270, "front"],
    [["f"], 180, "back"],
    [["r", "f"], 90, "back"],
    [["f", "r"], 270, "back"],
    [["f", "f"], 0, "front"],
  ])("puts it on the grid after %j with an angle of %i on the %s", (keys, angle, side) => {
    press(...keys);
    void tool().press?.(at(3.2, 4.8), false);
    void tool().press?.(at(3.2, 4.8), true);
    expect(place.mock.calls).toEqual([[HOLE, { at: [3, 5], angle, side }]]);
    expect(state.chosen).toBe(HOLE);
  });

  it("shows its picture as it is held, or its place until there is one", () => {
    press("r", "f");
    expect(tool(PICTURE).look(at(3.2, 4.8))).toEqual({
      carried: { what: PICTURE, by: [3, 5], hold: { degrees: 270, mirrored: true }, around: [0, 0] },
    });
    const { carried, aim } = tool().look(at(3.2, 4.8));
    expect([carried, aim?.length]).toEqual([undefined, 4]);
  });

  it("says what R and F do", () => {
    expect(tool().hint).toBe("Click where MountingHole_3.2mm_M3 goes. R turns it, F puts it on the back.");
    press("f");
    expect(tool().hint).toMatch(/F puts it on the front\.$/);
  });

  it("leaves X to the tracks, and puts it away with Escape", () => {
    expect(tool().keys?.x).toBeUndefined();
    press("Escape");
    expect(state).toEqual(NO_FOOTPRINT);
  });
});
