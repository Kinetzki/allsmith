import { describe, expect, it } from "vitest";

import { formatAngle, parseAngle } from "./angle";
import { namesInWords } from "./count";
import { formatArea, formatLength, formatLengthWithUnit, formatPosition, formatVolume, parseLength } from "./length";
import { formatDensity, formatWeight, parseDensity } from "./weight";

describe("lengths", () => {
  it.each([
    ["12", 12],
    ["12.5 mm", 12.5],
    ["12.5\u00a0mm", 12.5],
    [".5", 0.5],
    ["-3", -3],
    ["+3", 3],
    ["2cm", 20],
    ["0.1 m", 100],
    ["1/2 in", 12.7],
    ["3/4 in", 19.05],
    ["1 1/2\"", 38.1],
    ["-1/8 IN", -3.175],
    ["1'", 304.8],
    ["2 ft", 609.6],
    ["-1000 m", -1_000_000],
    ["10mil", 0.254],
    ["7.5 mils", 0.1905],
    ["0.1in", 2.54],
    ['0.1"', 2.54],
  ])("reads %s as millimetres", (text, mm) => {
    expect(parseLength(text, "millimeters")).toEqual({ ok: true, value: mm });
  });

  it.each([
    ["1", 25.4],
    ["1/16", 1.5875],
    ["10 mm", 10],
    ["8 mil", 0.2032],
  ])("reads %s in a project in inches", (text, mm) => {
    expect(parseLength(text, "inches")).toEqual({ ok: true, value: mm });
  });

  it.each([
    ["", "Enter a length."],
    ["1,5", "Use a dot for decimals."],
    ["1/0 in", "A fraction cannot be divided by zero."],
    ["5 miles", '"miles" is not a length unit. Use mm or in.'],
    ["ten", "Enter a length such as 12.5 or 1/2 in."],
    ["1e3", "Enter a length such as 12.5 or 1/2 in."],
    ["5 constructor", '"constructor" is not a length unit. Use mm or in.'],
    ["1 2", "Enter a length such as 12.5 or 1/2 in."],
    ["NaN", "Enter a length such as 12.5 or 1/2 in."],
    ["1000000.1", "That number is too large."],
    ["-1000.1 m", "That number is too large."],
    ["1000001/1", "That number is too large."],
    ["3 1/00", "A fraction cannot be divided by zero."],
  ])("explains what is wrong with %j", (text, reason) => {
    expect(parseLength(text, "millimeters")).toEqual({ ok: false, reason });
  });

  it("shows lengths, areas and volumes in the display unit", () => {
    expect(formatLength(12.70004, "millimeters")).toBe("12.7");
    expect(formatLength(-0.0001, "millimeters")).toBe("0");
    expect(formatLengthWithUnit(12.7, "inches")).toBe("0.5\u00a0in");
    expect(formatArea(645.16, "inches")).toBe("1\u00a0in²");
    expect(formatVolume(16387.064, "inches")).toBe("1\u00a0in³");
    expect(formatVolume(1234.567, "millimeters")).toBe("1234.57\u00a0mm³");
    expect(formatPosition([12.7, 25.4], "inches")).toBe("0.5, 1\u00a0in");
    expect(formatPosition([1, 2.5, -3], "millimeters")).toBe("1, 2.5, -3\u00a0mm");
  });
});

describe("weights", () => {
  it.each([
    [47.1, "47.1 g", "1.661 oz"],
    [0.0123456, "0.01235 g", "0.0004355 oz"],
    [999.94, "999.9 g", "2.204 lb"],
    [999.96, "1 kg", "2.205 lb"],
    [453.59, "453.6 g", "1 lb"],
    [1284.32, "1.284 kg", "2.831 lb"],
    [0, "0 g", "0 oz"],
  ])("tells %d g with four digits", (grams, metric, imperial) => {
    const shown = (["millimeters", "inches"] as const).map((units) => formatWeight(grams, units).replace("\u00a0", " "));
    expect(shown).toEqual([metric, imperial]);
  });

  it.each([
    ["1.24", 1240],
    [".7", 700],
    ["7.85 g/cm³", 7850],
    ["7.85\u00a0g/cm3", 7850],
    ["1.005g/cm^3", 1005],
    ["25", 25_000],
  ])("reads the density %s", (text, density) => {
    expect(parseDensity(text)).toEqual({ ok: true, value: density });
    expect(parseDensity(formatDensity(density))).toEqual({ ok: true, value: density });
  });

  it.each([
    ["", "Enter a number such as 1.24."],
    ["1,24", "Enter a number such as 1.24."],
    ["-1", "Enter a number such as 1.24."],
    ["1240 kg/m³", "Enter a number such as 1.24."],
    ["0", "Enter a density above 0 and up to 25\u00a0g/cm³."],
    ["25.1", "Enter a density above 0 and up to 25\u00a0g/cm³."],
    ["9".repeat(400), "Enter a density above 0 and up to 25\u00a0g/cm³."],
  ])("explains what is wrong with the density %j", (text, reason) => {
    expect(parseDensity(text)).toEqual({ ok: false, reason });
  });
});

describe("names", () => {
  it.each([
    [[], ""],
    [["U3"], "U3"],
    [["U3", "C7"], "U3 and C7"],
    [["U3", "C7", "R1"], "U3, C7 and R1"],
    [["U3", "C7", "R1", "R2"], "U3, C7 and 2 more"],
    [["U3", "C7", "R1", "R2", "R3", "R4"], "U3, C7 and 4 more"],
  ])("says %j in words", (names, words) => {
    expect(namesInWords(names)).toBe(words);
  });

  it.each([
    [["U3", "C7", "R1", "R2", "R3"], "U3, C7, R1, R2 and R3"],
    [["U3", "C7", "R1", "R2", "R3", "R4"], "U3, C7, R1, R2 and 2 more"],
  ])("names up to five of %j when there is room for them", (names, words) => {
    expect(namesInWords(names, 5)).toBe(words);
  });
});

describe("angles", () => {
  it.each([
    ["45", 45],
    ["45°", 45],
    ["-12.5 deg", -12.5],
  ])("reads %s", (text, degrees) => expect(parseAngle(text)).toEqual({ ok: true, value: degrees }));

  it("refuses anything else", () => {
    expect(parseAngle("1 rad").ok).toBe(false);
    expect(parseAngle("").ok).toBe(false);
    expect(parseAngle("1000001")).toEqual({ ok: false, reason: "That number is too large." });
  });

  it("shows no trailing zeros", () => expect(formatAngle(90.00004)).toBe("90"));
});
