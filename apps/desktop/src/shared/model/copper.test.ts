import { describe, expect, it } from "vitest";

import { copperOf, copperOnOffer, formatCopper } from "./copper";

describe("T-BOARDUI-17 the copper of a board", () => {
  it.each([
    [0.0175, "17.5 µm (½ oz)"],
    [0.035, "35 µm (1 oz)"],
    [0.07, "70 µm (2 oz)"],
    [0.0875, "87.5 µm (2½ oz)"],
    [0.105, "105 µm (3 oz)"],
    [0.1225, "122.5 µm (3½ oz)"],
    [0.14, "140 µm (4 oz)"],
    [0.1575, "157.5 µm (4½ oz)"],
    [0.05, "50 µm"],
    [0.03556, "35.56 µm"],
    [0.0005, "0.5 µm"],
    [1, "1000 µm"],
  ])("T-BOARDUI-17 writes %d mm as %s", (mm, expected) => {
    expect(formatCopper(mm).replaceAll("\u00a0", " ")).toBe(expected);
  });

  it("T-BOARDUI-17 is the usual one unless the board says something else", () => {
    expect(copperOf({})).toEqual({ outer: 0.035, inner: 0.0175 });
    expect(copperOf({ copper_thickness: { outer: 0.07, inner: 0.035 } })).toEqual({ outer: 0.07, inner: 0.035 });
  });

  it("T-BOARDUI-17 offers what is sold, and in its place what the board has now", () => {
    const sold = [0.0175, 0.035, 0.07, 0.0875, 0.105, 0.1225, 0.14, 0.1575];
    expect(copperOnOffer(0.035)).toEqual(sold);
    expect(copperOnOffer(0.05)).toEqual([0.0175, 0.035, 0.05, 0.07, 0.0875, 0.105, 0.1225, 0.14, 0.1575]);
  });
});
