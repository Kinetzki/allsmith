import { describe, expect, it } from "vitest";

import type { Vec2 } from "../../../shared/geometry/vector";
import { runsBothWays } from "./crossing";

describe("an outline that runs both ways", () => {
  it.each<[string, Vec2[], boolean]>([
    ["is not one with two corners", [[0, 0], [5, 5]], false],
    ["is not a square", [[0, 0], [10, 0], [10, 10], [0, 10]], false],
    ["is not a square the other way round", [[0, 10], [10, 10], [10, 0], [0, 0]], false],
    ["is not one with a corner that points inwards", [[0, 0], [10, 0], [10, 10], [5, 3], [0, 10]], false],
    ["is a bow tie", [[0, 0], [10, 10], [10, 0], [0, 10]], true],
    ["is not a star with five points", [[0, 10], [6, -8], [-9.5, 3], [9.5, 3], [-6, -8]], false],
    ["is not one that goes around twice", [[0, 0], [10, 0], [10, 10], [0, 10], [0, 0], [10, 0], [10, 10], [0, 10]], false],
    ["is not one with a corner that touches a side", [[0, 0], [10, 0], [10, 10], [5, 0], [0, 10]], false],
    ["is one with a corner on a side that it passes there", [[0, 0], [10, 0], [10, 10], [5, 0], [5, -5]], true],
    ["is one with a corner on a slanting side that it passes there", [[0, 0], [10, 10], [0, 10], [5, 5], [9, 0]], true],
    ["is not one that goes out and back on one line", [[0, 0], [10, 0], [10, 10], [17, 13], [10, 10], [0, 10]], false],
    ["is one whose crossing lies between all heights", [[0, 0], [10, 0], [0.1, 9], [9.9, 9]], true],
    ["is one that crosses itself by a tenth of a millimetre", [[0, 0], [10, 0], [10, 10], [5, -0.1], [0, 10]], true],
  ])("%s", (_, outline, expected) => {
    expect(runsBothWays(outline)).toBe(expected);
    // It does not matter where it begins, and how it lies.
    expect(runsBothWays([...outline.slice(2), ...outline.slice(0, 2)])).toBe(expected);
    expect(runsBothWays(outline.map(([x, y]): Vec2 => [-y, x]))).toBe(expected);
  });
});
