import { describe, expect, it } from "vitest";

import { rectangularEdge, whyNoRadius, whyNoSide } from "./boardEdge";

describe("a rectangular edge", () => {
  it("has its lower left corner at the origin", () => {
    expect(rectangularEdge(36, 24)).toEqual([{ type: "rectangle", from: [0, 0], to: [36, 24] }]);
  });

  it("has sides and arcs that meet end to end when its corners are round", () => {
    expect(rectangularEdge(30, 20, 5)).toEqual([
      { type: "arc", start: [25, 0], middle: [28.535534, 1.464466], end: [30, 5] },
      { type: "lines", points: [[30, 5], [30, 15]] },
      { type: "arc", start: [30, 15], middle: [28.535534, 18.535534], end: [25, 20] },
      { type: "lines", points: [[25, 20], [5, 20]] },
      { type: "arc", start: [5, 20], middle: [1.464466, 18.535534], end: [0, 15] },
      { type: "lines", points: [[0, 15], [0, 5]] },
      { type: "arc", start: [0, 5], middle: [1.464466, 1.464466], end: [5, 0] },
      { type: "lines", points: [[5, 0], [25, 0]] },
    ]);
  });

  it("has no sides without a length", () => {
    expect(rectangularEdge(30, 20, 10).map(({ type }) => type)).toEqual(["arc", "arc", "lines", "arc", "arc", "lines"]);
  });

  it.each([
    [undefined, undefined],
    [0.001, undefined],
    [1000, undefined],
    [0, "Must be above 0 and at most 1000 mm."],
    [-5, "Must be above 0 and at most 1000 mm."],
    [1000.1, "Must be above 0 and at most 1000 mm."],
  ])("can have a side of %s mm or says why not", (mm, reason) => expect(whyNoSide(mm)).toBe(reason));

  it.each([
    [undefined, undefined],
    [0, undefined],
    [10, undefined],
    [10.5, "Must be at most 10 mm, half of the shorter side."],
    [-1, "Must not be below 0."],
  ])("can have a radius of %s mm or says why not", (radius, reason) => expect(whyNoRadius(radius, 30, 20)).toBe(reason));
});
