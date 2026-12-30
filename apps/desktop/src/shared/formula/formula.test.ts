import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import type { NamedNumber } from "../contract";
import { following } from "./following";
import { offered, wordAt } from "./offering";
import { countIn, formulaIn, startOf, workOut } from "./workOut";

interface Cases {
  numbers: Record<string, number>;
  results: [string, number][];
  refused: string[];
}

/** The session's own tests read the same list. */
const cases: Cases = JSON.parse(
  readFileSync(join(import.meta.dirname, "../../../../../crates/shared/formula/cases.json"), "utf8"),
);
const named = (numbers: Record<string, number>): NamedNumber[] =>
  Object.entries(numbers).map(([name, value]) => ({ name, value, formula: String(value) }));
const numbers = named(cases.numbers);

const reasonOf = (formula: string) => {
  const result = workOut(formula, numbers);
  return result.ok ? `gives ${result.value}` : result.reason;
};

describe("T-PANEL-62 working out a formula", () => {
  it.each(cases.results)("T-PANEL-62 gives the same for %j as the session: %d", (formula, expected) => {
    const result = workOut(formula, numbers);
    if (!result.ok) throw new Error(result.reason);
    expect(Math.abs(result.value - expected)).toBeLessThanOrEqual(1e-9 * Math.max(Math.abs(expected), 1));
    expect(Object.is(result.value, -0)).toBe(false);
  });

  it.each(cases.refused)("T-PANEL-62 refuses %j like the session", (formula) => {
    expect(workOut(formula, numbers).ok).toBe(false);
  });

  it.each([
    ["wall + x", 'There is no number called "x".'],
    ["1,5", "Use a dot for decimals."],
    ["2 wall", '"wall" is no unit. Use mm, cm, m, in, mil or deg, or put a sign such as * before it.'],
    ["wall wall", '"wall" is not expected after "wall".'],
    ["* 2", '"*" is not expected at the beginning.'],
    ["= 2", '"=" cannot be part of a formula.'],
    ["sin(1, 2)", '"sin" takes one number.'],
    ["4 / 0", "The formula divides by zero."],
  ])("T-PANEL-62 says what is wrong with %j", (formula, reason) => {
    expect(reasonOf(formula)).toBe(reason);
  });

  it("T-PANEL-62 keeps to the limits of the session", () => {
    const ones = (count: number) => "1".repeat(count);
    expect(reasonOf(`0*${ones(300)}`)).toBe("gives 0");
    expect(reasonOf(`${" ".repeat(499)}0`)).toBe("gives 0");
    expect(reasonOf(`${" ".repeat(500)}0`)).toBe("A formula can have at most 500 characters.");
    for (const [open, close] of [["(", ")"], ["abs(", ")"], ["-", ""]] as const) {
      const nested = (count: number) => `${open.repeat(count)}1${close.repeat(count)}`;
      expect(reasonOf(nested(50))).toBe("gives 1");
      expect(reasonOf(nested(51))).toBe("The formula is nested too deeply.");
    }
  });

  it("T-PANEL-62 tells an unfinished formula from a wrong one", () => {
    const isUnfinished = (formula: string) => {
      const result = workOut(formula, numbers);
      return !result.ok && result.isUnfinished;
    };
    expect(["", "2 *", "(wall", "min(1,", "2 ^ -"].filter(isUnfinished)).toHaveLength(5);
    expect(["2", "wall +* 2", "x", "1)"].filter(isUnfinished)).toEqual([]);
  });
});

describe("T-PANEL-62 formulas in a step", () => {
  const depth = { type: "blind", depth: 5 };

  it("T-PANEL-62 puts each result in its place and leaves the rest alone", () => {
    const given = { type: "hole", diameter: 1, depth, thread: null };
    const { fields, formulas } = following(given, { "depth.depth": "wall * 2", diameter: undefined }, numbers);
    expect(fields).toEqual({ ...given, depth: { type: "blind", depth: 4 } });
    expect(formulas).toEqual({ "depth.depth": "wall * 2" });
    expect(depth.depth).toBe(5);
  });

  it("T-PANEL-62 leaves out a formula whose number is gone, and keeps one that gives nothing", () => {
    const given = { diameter: 1, depth: { type: "through" } };
    const { fields, formulas } = following(given, { "depth.depth": "wall", "style.angle": "wall", diameter: "x" }, numbers);
    expect(fields).toEqual({ diameter: Number.NaN, depth: { type: "through" } });
    expect(formulas).toEqual({ diameter: "x" });
  });

  it.each([
    [3, 3],
    [2.9999999999, 3],
    [0, 0],
    [2.5, Number.NaN],
    [-1, Number.NaN],
  ])("T-PANEL-62 takes %d for a count: %d", (result, count) => {
    expect(countIn(result)).toBe(count);
  });

  it.each([
    ["= wall", "wall"],
    ["  =2 ", "2"],
    ["=", ""],
    ["12", undefined],
    ["", undefined],
  ])("T-PANEL-62 finds the formula in %j", (text, formula) => {
    expect(formulaIn(text)).toBe(formula);
  });
});

describe("T-PANEL-62 offering names", () => {
  const known = named({ wall: 2, side_wall: 3, Width: 4, gap: 5 });
  /** The bar stands for the caret. */
  const at = (marked: string) => {
    const caret = marked.indexOf("|");
    const text = marked.replace("|", "");
    const start = startOf(text) ?? 0;
    const word = wordAt(text, start, caret);
    return word && { replaced: text.slice(word.from, word.to), names: offered(known, word).map(({ name }) => name) };
  };

  it("T-PANEL-62 puts those first that begin with what was typed, in any case", () => {
    expect(at("= w|")?.names).toEqual(["wall", "Width", "side_wall"]);
    expect(at("= 2*WALL|")?.names).toEqual(["wall", "side_wall"]);
    expect(at("=|")?.names).toEqual(["wall", "side_wall", "Width", "gap"]);
    expect(at("= x|")?.names).toEqual([]);
  });

  it("T-PANEL-62 replaces the whole word around the caret", () => {
    expect(at("= 2 * si|de + 1")).toEqual({ replaced: "side", names: ["side_wall"] });
    expect(at("= wa|ll_2")?.replaced).toBe("wall_2");
  });

  it.each(["= 2 |", "= 2 * |", "= 2m|", "= 2.m|", "= gap|", "= (1 + 2)|"])("T-PANEL-62 offers nothing at %j", (text) => {
    expect(at(text)?.names ?? []).toEqual([]);
  });

  it("T-PANEL-62 shows eight at the most", () => {
    const many = named(Object.fromEntries([...Array(12).keys()].map((index) => [`n${index}`, index])));
    expect(offered(many, { from: 0, to: 0, typed: "" })).toHaveLength(8);
  });
});
