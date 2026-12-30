import { describe, expect, it } from "vitest";

import { type HoleStyle, screws } from "../contract";
import { type HoleNumbers, holeFor, recognized, screwSizes, stillFor } from "./screws";

const SIMPLE: HoleStyle = { type: "simple" };
const hole = (diameter: number, numbers: Partial<HoleNumbers> = {}): HoleNumbers => ({
  diameter,
  depth: { type: "through" },
  style: SIMPLE,
  thread: null,
  ...numbers,
});
const deep = (depth: number) => ({ depth: { type: "blind", depth } }) as const;
const known = (numbers: HoleNumbers) => {
  const found = recognized(numbers);
  return found && `${found.size} ${found.fit}`;
};

describe("T-FASTEN-01 the hole for a screw", () => {
  it("T-FASTEN-01 is recognized by the numbers of the table, whichever it is", () => {
    for (const expected of screws.holes) {
      const { diameter, style, thread, depth } = expected;
      expect(recognized(hole(diameter, { style, thread, ...(depth !== null && deep(depth)) }))).toEqual(expected);
    }
    expect(screwSizes).toEqual(["M1.6", "M2", "M2.5", "M3", "M4", "M5", "M6", "M8", "M10"]);
  });

  it.each<[string, HoleNumbers]>([
    ["it is wider by a hundredth", hole(3.41)],
    ["its counterbore is narrower by a hundredth", hole(3.4, { style: { type: "counterbore", diameter: 6.49, depth: 3.4 } })],
    ["its counterbore is deeper by a hundredth", hole(3.4, { style: { type: "counterbore", diameter: 6.5, depth: 3.41 } })],
    ["its cone is steeper", hole(3.4, { style: { type: "countersink", diameter: 6.9, angle: 82 } })],
    ["a number is missing", hole(3.4, { style: { type: "countersink", diameter: Number.NaN, angle: 90 } })],
    ["it has no diameter yet", { ...hole(0), diameter: undefined }],
    ["nothing says that a thread belongs into it", hole(5)],
    ["it is for another thread", hole(5, { thread: "M6x0.75" })],
    ["a thread is noted where a screw would go through", hole(7, { thread: "M8x1" })],
    ["it is as wide as for an insert, but goes through", hole(8)],
  ])("T-FASTEN-01 is not recognized if %s", (_, numbers) => {
    expect(known(numbers)).toBeUndefined();
  });

  it("T-FASTEN-01 is told apart by its depth from others that are as wide", () => {
    const widths: [number, number, string][] = [
      [4, 5, "M2.5 insert"],
      [4, 6.7, "M3 insert"],
      [3.2, 4, "M2 insert"],
      [3.2, 10, "M3 fine"],
      [6.4, 10.5, "M5 insert"],
    ];
    for (const [diameter, depth, expected] of widths) expect(known(hole(diameter, deep(depth)))).toBe(expected);
    expect(known(hole(6.4))).toBe("M6 fine");
    expect(stillFor("M3", "insert", hole(4, deep(8)))?.size).toBe("M3");
    expect(stillFor("M3", "insert", hole(4.1))).toBeUndefined();
  });

  it("T-FASTEN-01 is missing where the norms have none", () => {
    expect(holeFor("M3", "medium", "countersink")?.style).toEqual({ type: "countersink", diameter: 6.9, angle: 90 });
    expect(holeFor("M1.6", "medium", "countersink")).toBeUndefined();
    expect(holeFor("M8", "insert", "simple")).toBeUndefined();
    expect(holeFor("M3", "thread", "counterbore")).toBeUndefined();
  });
});
