import { describe, expect, it } from "vitest";

import type { Vec2 } from "../../../shared/geometry/vector";
import { crossesItself } from "./crossing";

describe("an outline", () => {
  it.each<[string, Vec2[], boolean]>([
    ["with two corners", [[0, 0], [5, 5]], false],
    ["of a square", [[0, 0], [10, 0], [10, 10], [0, 10]], false],
    ["the other way round", [[0, 10], [10, 10], [10, 0], [0, 0]], false],
    ["with a corner that points inwards", [[0, 0], [10, 0], [10, 10], [5, 3], [0, 10]], false],
    ["like a bow tie", [[0, 0], [10, 10], [10, 0], [0, 10]], true],
    ["like a star with five points", [[0, 10], [6, -8], [-9.5, 3], [9.5, 3], [-6, -8]], true],
    ["that goes around twice", [[0, 0], [10, 0], [10, 10], [0, 10], [0, 0], [10, 0], [10, 10], [0, 10]], true],
    ["with a corner that touches a side", [[0, 0], [10, 0], [10, 10], [5, 0], [0, 10]], false],
    ["with a corner on a side that it passes there", [[0, 0], [10, 0], [10, 10], [5, 0], [5, -5]], true],
    ["with a corner on a slanting side that it passes there", [[0, 0], [10, 10], [0, 10], [5, 5], [9, 0]], true],
    ["that goes out and back on one line", [[0, 0], [10, 0], [10, 10], [17, 13], [10, 10], [0, 10]], false],
    ["whose crossing lies between all heights", [[0, 0], [10, 0], [0.1, 9], [9.9, 9]], true],
    ["that crosses itself by a tenth of a millimetre", [[0, 0], [10, 0], [10, 10], [5, -0.1], [0, 10]], true],
  ])("%s", (_, outline, crosses) => {
    expect(crossesItself(outline)).toBe(crosses);
    // It does not matter where it begins, and how it lies.
    expect(crossesItself([...outline.slice(2), ...outline.slice(0, 2)])).toBe(crosses);
    expect(crossesItself(outline.map(([x, y]): Vec2 => [-y, x]))).toBe(crosses);
  });
});
