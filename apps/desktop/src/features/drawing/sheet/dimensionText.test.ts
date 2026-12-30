import { describe, expect, it } from "vitest";

import type { TextPiece } from "../../../shared/contract";
import { fitText } from "../model/fitText";
import { textsOf } from "./dimensionText";

const plain = (text: string): TextPiece => ({ type: "plain", text });
const stacked = (upper: string, lower: string): TextPiece => ({ type: "stacked", upper, lower });

const texts = (...rows: TextPiece[][]) =>
  textsOf({ id: "d", text_at: [120, 130], outcome: { type: "value", value: 8, text: "", rows, lines: [], arrows: [] } });

const endOf = ({ at, width }: ReturnType<typeof texts>[number]) => at[0] + width;

// The exporter's tests t_drawexp_12 expect the same places.
describe("where the texts of a dimension stand", () => {
  it("puts rows below each other, around the middle", () => {
    const shown = texts([plain("4× M6x1")], [plain("⌀5 ↧10")], [plain("⌴ ⌀11 ↧6.4")]);
    for (const [index, level] of [135.6, 130, 124.4].entries()) {
      const text = shown[index]!;
      expect((text.at[0] + endOf(text)) / 2).toBeCloseTo(120, 9);
      expect([text.at[1], text.size]).toEqual([expect.closeTo(level - 1.75, 9), 3.5]);
    }
  });

  it("puts two limits above each other behind their size", () => {
    const [size, upper, lower, depth] = texts([plain("4× ⌀6.6"), stacked("+0.20", "−0.15"), plain("↧10")]);
    expect(upper!.at[0]).toBeCloseTo(endOf(size!) + 0.8, 9);
    expect(lower!.at[0]).toBeCloseTo(upper!.at[0], 9);
    expect(depth!.at[0]).toBeCloseTo(endOf(upper!) + 0.8, 9);
    expect((size!.at[0] + endOf(depth!)) / 2).toBeCloseTo(120, 9);
    expect([size, upper, lower, depth].map((text) => text!.at[1])).toEqual([128.25, 130.5, 127, 128.25]);
    expect([size, upper, lower, depth].map((text) => text!.size)).toEqual([3.5, 2.5, 2.5, 3.5]);
  });

  it.each([
    ["+0.1", "0", 1],
    ["0", "−0.1", 0],
  ])("puts a 0 at the digits: %s and %s", (upper, lower, zero) => {
    const shown = texts([plain("40"), stacked(upper, lower), plain(")")]);
    const [bare, signed] = [shown[1 + zero]!, shown[2 - zero]!];
    expect(bare.at[0] - signed.at[0]).toBeCloseTo(fitText("+", 2.5, 100).width, 9);
    expect(shown[3]!.at[0]).toBeCloseTo(endOf(signed) + 0.8, 9);
  });

  it("shows a question mark for a dimension without a value", () => {
    const [lost] = textsOf({ id: "d", text_at: [10, 20], outcome: { type: "dangling", reason: "" } });
    expect(lost).toMatchObject({ text: "?", size: 3.5 });
    expect(lost!.at[1]).toBe(18.25);
  });
});
