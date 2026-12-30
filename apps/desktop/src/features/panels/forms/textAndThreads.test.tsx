import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt } from "../../../../test/support/details";
import { fill, submit, tick } from "../../../../test/support/form";
import { openSample } from "../../../../test/support/open";
import {
  alerts,
  asked,
  chosen,
  face,
  input,
  open,
  openStep,
  openWithNumbers,
  optionsOf,
  Panel,
  pickPart,
  sent,
  start,
  STEP,
} from "../../../../test/support/partForm";
import { IDS } from "../../../dev/sample";
import type { FeatureKind, ShapeRef } from "../../../shared/contract";
import { useSession } from "../../../shared/state/session";
import { FeatureToolbar } from "./FeatureToolbar";

const [TOP, WALL] = [1, 6];
const PART_OF_IT = "Only a part of the face";
const wall: ShapeRef = { kind: "face", name: `${IDS.hole}/wall/0`, neighbors: [] };

const kinds = (fake: Awaited<ReturnType<typeof open>>) => sent(fake).map(({ kind }) => kind);

describe("T-PANEL-67 text", () => {
  it("T-PANEL-67 is engraved in the middle of a face that is picked", async () => {
    const fake = await open();
    start("text");
    const size = ["Height", "Depth", "[To the other side]"];
    const place = ["Position X", "Position Y", "Alignment", "Angle"];
    expect(asked()).toEqual(["Text", "On", "Face", "Offset", "Result", "Body", ...size, ...place, "Insert"]);
    expect([chosen("Result"), chosen("Alignment")]).toEqual(["Cut from a body", "Centered there"]);
    fill("Text", "Ø8 % east");
    await pickPart("face", TOP);
    fill("Height", "5");
    fill("Angle", "90");
    await submit("Add");
    const on = { plane: { type: "face", face: face("top"), offset: 0 }, operation: { type: "cut", target: null } };
    const middle = { x: 0, y: 0, align: "center", angle: 90, reverse: false };
    expect(kinds(fake)).toEqual([{ type: "text", text: "Ø8 % east", ...on, height: 5, depth: 0.5, ...middle }]);
  });

  it("T-PANEL-67 cannot be saved without letters or without its face", async () => {
    const fake = await open();
    start("text");
    for (const nothing of ["", "  "]) {
      fill("Text", nothing);
      await submit("Add");
      expect(alerts()).toEqual(["Enter a text.", "Pick a flat face."]);
    }
    fill("Text", "A");
    expect(alerts()).toEqual(["Pick a flat face."]);
    expect(sent(fake)).toEqual([]);
  });

  it("T-PANEL-67 stands on the ground as a body of its own where there is none", async () => {
    const fake = await openSample((project) => {
      for (const part of project.parts) part.features = [];
    });
    render(<Panel />);
    start("text");
    expect([chosen("On"), chosen("Result")]).toEqual(["Top (XY)", "New body"]);
    fill("Text", "A");
    await submit("Add");
    expect(kinds(fake)).toMatchObject([{ plane: { type: "xy", offset: 0 }, operation: { type: "new_body" } }]);
  });

  it("T-PANEL-67 follows numbers, shows what it has and can be repeated", async () => {
    const fake = await openWithNumbers();
    start("text");
    fill("Text", "A");
    await pickPart("face", TOP);
    fill("Position X", "= -wall");
    fill("Depth", "= gap / 2");
    await submit("Add");
    expect(sent(fake)).toMatchObject([{ kind: { x: -2, depth: 0.25 }, formulas: { x: "-wall", depth: "gap / 2" } }]);
    start("linear_pattern");
    expect(chosen("Repeat")).toBe("Text 1");
    expect(optionsOf("Together with")).toContain("Post");
  });

  it("T-PANEL-67 shows the reason at the field that the session refuses", async () => {
    const fake = await open();
    start("text");
    fill("Text", "A".repeat(101));
    await pickPart("face", TOP);
    const field = "feature.kind.text";
    const message = `invalid value for ${field}: must be at most 100 characters`;
    fake.refuse("change_apply", { code: "INVALID_ARGS", message, details: { field } });
    await submit("Add");
    expect(noteAt("Text")).toBe("Must be at most 100 characters.");
  });
});

describe("T-PANEL-67 threads", () => {
  it("T-PANEL-67 is cut into a round face, and usual play for printing is named", async () => {
    const fake = await open();
    start("thread");
    const ends = [`[${PART_OF_IT}]`, "[Begins at the other end]"];
    expect(asked()).toEqual(["Round face", "Pitch", ...ends, "[Left-handed]", "Play", "Insert"]);
    expect(noteAt("Play")).toContain("0.1 to 0.2 mm");
    await submit("Add");
    expect(alerts()).toEqual(["Pick a round face."]);
    await pickPart("face", TOP);
    expect(alerts()).toEqual(["Pick the side of a shaft or of a hole."]);
    await pickPart("face", WALL);
    fill("Pitch", "1.5");
    fill("Play", "0.15");
    await submit("Add");
    const usual = { from_end: false, left_handed: false };
    expect(kinds(fake)).toEqual([{ type: "thread", face: wall, pitch: 1.5, play: 0.15, ...usual }]);
  });

  it("T-PANEL-67 goes along a part of the face only, from either end", async () => {
    const thread: FeatureKind = { type: "thread", face: wall, pitch: 1, from_end: false, left_handed: true, play: 0.1 };
    const fake = await openStep(thread);
    expect([input("Pitch").value, input("Left-handed").checked, input(PART_OF_IT).checked]).toEqual(["1", true, false]);
    tick(PART_OF_IT);
    await submit("Apply");
    expect(alerts()).toEqual(["Enter a length."]);
    fill("Length", "6");
    tick("Begins at the other end");
    await submit("Apply");
    expect(sent(fake)).toMatchObject([{ feature: STEP, kind: { ...thread, length: 6, from_end: true } }]);
  });

  it("T-PANEL-67 needs a body to begin with, which text does not", async () => {
    await openSample((project) => {
      for (const part of project.parts) part.features = [];
    });
    render(<Toolbar />);
    const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
    expect([button("Thread").disabled, button("Text").disabled]).toEqual([true, false]);
    expect(button("Thread").title).toBe("Thread: Needs a body");
  });
});

function Toolbar() {
  const part = useSession((state) => state.snapshot?.project.parts[0]);
  const state = useSession((state) => state.snapshot?.parts[IDS.bracket]);
  return part ? <FeatureToolbar part={part} state={state} /> : null;
}
