import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, submit } from "../../../../test/support/form";
import {
  alerts,
  asked,
  choice,
  chosen,
  edit,
  input,
  open,
  openStep,
  openWithNumbers,
  optionsOf,
  sent,
  start,
} from "../../../../test/support/partForm";
import { IDS } from "../../../dev/sample";
import type { FeatureKind } from "../../../shared/contract";

type HoleKind = Extract<FeatureKind, { type: "hole" }>;

const hole = (numbers: Partial<HoleKind>): HoleKind => ({
  type: "hole",
  sketch: IDS.holeSketch,
  diameter: 3.4,
  depth: { type: "through" },
  style: { type: "simple" },
  thread: null,
  target: null,
  ...numbers,
});
const isShown = (label: string) => screen.queryByLabelText(label) !== null;
/** The screw that the form shows, with the fit. */
const screw = () => [chosen("Screw"), ...(isShown("Fit") ? [chosen("Fit")] : [])];
const values = (...labels: string[]) => labels.map((label) => input(label).value);
const blind = (depth: number) => ({ depth: { type: "blind", depth } }) as const;

describe("T-PANEL-68 a hole for a screw", () => {
  it("T-PANEL-68 takes its numbers from the table and stays an ordinary hole", async () => {
    const fake = await open();
    start("hole");
    expect(asked()).toEqual(["Points in", "Screw", "Head", "Diameter", "Depth", "Thread", "Body", "Insert"]);
    expect(screw()).toEqual(["Own size"]);
    fill("Points in", "Sketch 2");
    fill("Screw", "M3");
    expect([screw(), values("Diameter"), chosen("Head")]).toEqual([["M3", "Medium"], ["3.4"], "None"]);
    fill("Head", "Counterbore");
    expect(values("Diameter", "Head diameter", "Head depth")).toEqual(["3.4", "6.5", "3.4"]);
    fill("Fit", "Fine");
    expect([screw(), values("Diameter", "Head diameter")]).toEqual([["M3", "Fine"], ["3.2", "6.5"]]);
    fill("Screw", "M4");
    expect([screw(), values("Diameter", "Head diameter", "Head depth")]).toEqual([["M4", "Fine"], ["4.3", "8", "4.4"]]);
    fill("Head", "Countersink");
    expect(values("Diameter", "Head diameter", "Head angle")).toEqual(["4.3", "9.2", "90"]);
    await submit("Add");
    const kind = hole({ diameter: 4.3, style: { type: "countersink", diameter: 9.2, angle: 90 } });
    expect(sent(fake)).toMatchObject([{ kind }]);
    expect(Object.keys(sent(fake)[0] ?? {})).not.toContain("screw");
  });

  it("T-PANEL-68 notes the thread that is cut into it, and drops the note with that", async () => {
    await open();
    start("hole");
    fill("Screw", "M3");
    fill("Head", "Counterbore");
    fill("Fit", "To cut a thread");
    expect([values("Diameter", "Thread"), chosen("Head"), screw()]).toEqual([
      ["2.5", "M3x0.5"],
      "None",
      ["M3", "To cut a thread"],
    ]);
    fill("Fit", "Coarse");
    expect(values("Diameter", "Thread")).toEqual(["3.6", ""]);
  });

  it("T-PANEL-68 is as deep as an insert needs it, and as before without one", async () => {
    const fake = await open();
    start("hole");
    fill("Points in", "Sketch 2");
    fill("Screw", "M3");
    fill("Fit", "For an insert");
    expect([chosen("Depth"), values("Diameter", "Hole depth")]).toEqual(["To a depth", ["4", "6.7"]]);
    fill("Screw", "M4");
    expect([screw(), values("Diameter", "Hole depth")]).toEqual([["M4", "For an insert"], ["5.6", "9.1"]]);
    fill("Screw", "M8");
    expect([screw(), chosen("Depth"), isShown("Hole depth")]).toEqual([["M8", "Medium"], "Through everything", false]);

    fill("Depth", "To a depth");
    fill("Hole depth", "20");
    fill("Screw", "M3");
    fill("Fit", "For an insert");
    fill("Fit", "Medium");
    expect(values("Hole depth")).toEqual(["20"]);
    fill("Fit", "For an insert");
    fill("Hole depth", "8");
    expect(screw()).toEqual(["M3", "For an insert"]);
    fill("Fit", "Medium");
    expect(values("Hole depth")).toEqual(["8"]);
    await submit("Add");
    expect(sent(fake)).toMatchObject([{ kind: hole(blind(8)) }]);
  });

  it("T-PANEL-68 has its own size as soon as a number is changed, and the screw again with the old one", async () => {
    await open();
    start("hole");
    fill("Screw", "M3");
    fill("Diameter", "3.5");
    expect(screw()).toEqual(["Own size"]);
    fill("Diameter", "3.4");
    expect(screw()).toEqual(["M3", "Medium"]);
    fill("Head", "Counterbore");
    fill("Head depth", "4");
    expect(screw()).toEqual(["Own size"]);
    fill("Diameter", "wide");
    expect(screw()).toEqual(["Own size"]);
  });

  it("T-PANEL-68 keeps the numbers when an own size is chosen, and asks for those of a head", async () => {
    await open();
    start("hole");
    fill("Screw", "M3");
    fill("Screw", "Own size");
    expect([screw(), values("Diameter")]).toEqual([["Own size"], ["3.4"]]);
    fill("Head", "Counterbore");
    expect(values("Head diameter", "Head depth")).toEqual(["", ""]);
    fill("Screw", "M5");
    expect([screw(), values("Diameter", "Head diameter", "Head depth")]).toEqual([
      ["M5", "Medium"],
      ["5.5", "10", "5.4"],
    ]);
  });

  it("T-PANEL-68 offers what the table has for a size", async () => {
    await open();
    start("hole");
    expect(optionsOf("Screw")).toEqual(["Own size", "M1.6", "M2", "M2.5", "M3", "M4", "M5", "M6", "M8", "M10"]);
    fill("Screw", "M6");
    expect(optionsOf("Fit")).toEqual(["Fine", "Medium", "Coarse", "To cut a thread", "For an insert"]);
    fill("Screw", "M8");
    expect(optionsOf("Fit")).toEqual(["Fine", "Medium", "Coarse", "To cut a thread"]);
    fill("Head", "Countersink");
    fill("Screw", "M1.6");
    expect([screw(), chosen("Head")]).toEqual([["M1.6", "Medium"], "None"]);
    fill("Head", "Countersink");
    expect([screw(), values("Diameter", "Head diameter", "Head angle")]).toEqual([["Own size"], ["1.8", "", "90"]]);
  });

  it.each<[string[], Partial<HoleKind>]>([
    [["M3", "Medium"], {}],
    [["M3", "Medium"], { ...blind(12), style: { type: "counterbore", diameter: 6.5, depth: 3.4 } }],
    [["M5", "To cut a thread"], { diameter: 4.2, thread: "M5x0.8" }],
    [["M2.5", "For an insert"], { diameter: 4, ...blind(5) }],
    [["Own size"], { diameter: 4.2 }],
    [["Own size"], { diameter: 4, ...blind(12) }],
    [["Own size"], { style: { type: "counterbore", diameter: 7, depth: 3.4 } }],
  ])("T-PANEL-68 shows %j for an old hole with such numbers", async (expected, numbers) => {
    await openStep(hole(numbers));
    expect(screw()).toEqual(expected);
  });

  it("T-PANEL-68 ends the formulas of the numbers that it fills in, and no others", async () => {
    const fake = await openWithNumbers();
    start("hole");
    fill("Points in", "Sketch 2");
    fill("Diameter", "= wall * 1.7");
    fill("Depth", "To a depth");
    fill("Hole depth", "= wall * 4");
    expect(screw()).toEqual(["M3", "Medium"]);
    fill("Head", "Counterbore");
    fill("Head depth", "= wall + 1.4");
    expect(screw()).toEqual(["M3", "Medium"]);
    fill("Fit", "Coarse");
    expect(values("Diameter", "Head depth", "Hole depth")).toEqual(["3.6", "3.4", "= wall * 4"]);
    await submit("Add");
    const style = { type: "counterbore", diameter: 6.5, depth: 3.4 } as const;
    expect(sent(fake)).toEqual([
      expect.objectContaining({ kind: hole({ diameter: 3.6, ...blind(8), style }), formulas: { "depth.depth": "wall * 4" } }),
    ]);
  });

  it("T-PANEL-68 changes the hole of a step, and shows what is refused at the field that it filled in", async () => {
    const fake = await open();
    edit(IDS.hole);
    expect([screw(), values("Diameter")]).toEqual([["M8", "Coarse"], ["10"]]);
    fill("Fit", "Medium");
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: "invalid value for feature.kind.diameter: must be smaller",
      details: { field: "feature.kind.diameter" },
    });
    await submit("Apply");
    expect([alerts(), input("Diameter").getAttribute("aria-invalid")]).toEqual([["Must be smaller."], "true"]);
    fireEvent.change(choice("Screw"), { target: { value: "M6" } });
    expect(alerts()).toEqual([]);
    await submit("Apply");
    expect(sent(fake).at(-1)).toMatchObject({ type: "edit_feature", kind: hole({ diameter: 6.6 }) });
  });
});
