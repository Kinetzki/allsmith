import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ASSEMBLY, BRACKET, open, PIN } from "../../../../test/support/assembly";
import { reasons } from "../../../../test/support/details";
import { holdBack, pickOn } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { open as openPart } from "../../../../test/support/partForm";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { IDS } from "../../../dev/sample";
import type { Command, MeasuredPair, ShapeRef } from "../../../shared/contract";

const [PLATE, BLOCK] = [{ part: IDS.bracket }, { part: IDS.pin }];
const [BOTTOM, TOP, WALL] = [0, 1, 6];

const answer = (content: Partial<MeasuredPair>): MeasuredPair => ({
  distance: 1,
  points: null,
  shares_space: false,
  angle: null,
  between: [],
  boxes: [],
  ...content,
});

const topOf = (feature: string): ShapeRef => ({ kind: "face", name: `${feature}/top`, neighbors: [] });

const liftPin = (z: number): Command => ({
  type: "place_instance",
  assembly: ASSEMBLY,
  instance: PIN,
  placement: { translation: [33, 18, z], rotation: [0, 0, 0, 1] },
  grounded: false,
});

/** The names and values of each block in the panel. */
const blocks = () =>
  [...screen.getByRole("region", { name: /^Selection/ }).querySelectorAll("dl")].map((facts) =>
    [...facts.querySelectorAll("dt")].map((name) => [name.textContent, name.nextElementSibling?.textContent]),
  );

async function pickBoth(): Promise<void> {
  await pickOn(PLATE, "face", TOP, BRACKET);
  await pickOn(BLOCK, "face", TOP, PIN, true);
  await settle();
}

const asked = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "query_measure").map(({ args }) => args);

describe("T-PANEL-71 between two selected shapes", () => {
  it("T-PANEL-71 tells their distance, that of their planes and the angle, above what each of them is", async () => {
    const fake = await open();
    await pickOn(PLATE, "face", TOP, BRACKET);
    await settle();
    expect([blocks().length, asked(fake)]).toEqual([1, []]);
    await pickOn(BLOCK, "face", TOP, PIN, true);
    await settle();
    expect(asked(fake)).toEqual([
      {
        model: { type: "assembly", id: ASSEMBLY },
        a: { instance: BRACKET, component: null, shape: topOf(IDS.plate) },
        b: { instance: PIN, component: null, shape: topOf(IDS.pinBody) },
      },
    ]);
    expect(blocks()).toEqual([
      [["Distance", "30\u00a0mm"], ["Plane to plane", "30\u00a0mm"], ["Angle", "0°"]],
      [["Face", "Flat"], ["Area", expect.any(String)]],
      [["Face", "Flat"], ["Area", expect.any(String)]],
    ]);
  });

  it("T-PANEL-71 names every other distance, and no angle where there is none", async () => {
    const fake = await open();
    const between: MeasuredPair["between"] = [
      { from: "axis", to: "axis", distance: 12.5 },
      { from: "center", to: "plane", distance: 13 },
      { from: "line", to: "center", distance: 0 },
    ];
    fake.on("query_measure", () => answer({ distance: 0.12345, between }));
    await pickBoth();
    expect(blocks()[0]).toEqual([
      ["Distance", "0.123\u00a0mm"],
      ["Axis to axis", "12.5\u00a0mm"],
      ["Center to plane", "13\u00a0mm"],
      ["Line to center", "0\u00a0mm"],
    ]);
  });

  it("T-PANEL-71 tells nothing of the kind about three shapes", async () => {
    const fake = await open();
    await pickBoth();
    await pickOn(PLATE, "face", WALL, BRACKET, true);
    await settle();
    expect(screen.getByRole("region", { name: "Selection (3)" })).toBeDefined();
    expect([blocks().length, asked(fake).length]).toEqual([3, 1]);
    expect(screen.queryByText("Distance")).toBeNull();
  });

  it("T-PANEL-71 measures again after every change, and keeps the old numbers until then", async () => {
    const fake = await open();
    await pickBoth();
    const next = holdBack(fake, "query_measure", () => answer({ distance: 35 }));
    await changeAs(fake, "agent", [liftPin(17)]);
    expect(blocks()[0]?.[0]).toEqual(["Distance", "30\u00a0mm"]);
    await next();
    expect(blocks()[0]).toEqual([["Distance", "35\u00a0mm"]]);
  });

  it("T-PANEL-71 never shows the numbers of another pair", async () => {
    const fake = await open();
    await pickBoth();
    const next = holdBack(fake, "query_measure", ({ a }) =>
      answer({ distance: (a as { shape: ShapeRef }).shape.name.endsWith("bottom") ? 42 : 7 }),
    );
    for (const index of [BOTTOM, WALL]) {
      await pickOn(PLATE, "face", index, BRACKET);
      await pickOn(BLOCK, "face", TOP, PIN, true);
      await settle();
      expect([screen.queryByText("Distance"), screen.queryAllByText("Measuring…").length]).toEqual([null, 1]);
    }
    await next();
    expect(screen.queryByText("Distance")).toBeNull();
    await next();
    expect(blocks()[0]).toEqual([["Distance", "7\u00a0mm"]]);
  });

  it("T-PANEL-71 says why two shapes could not be measured", async () => {
    const fake = await open();
    fake.refuse("query_measure", { code: "KERNEL_TIMEOUT", message: "the geometry kernel took too long" });
    await pickBoth();
    expect(reasons()).toEqual(["The geometry kernel took too long."]);
    expect(blocks()).toHaveLength(2);
  });

  it("T-PANEL-71 measures in a part as well, in the units of the project", async () => {
    const fake = await openPart("inches");
    await pickOn(PLATE, "face", BOTTOM, null);
    await pickOn(PLATE, "face", TOP, null, true);
    await settle();
    expect(asked(fake)).toMatchObject([{ model: { type: "part", id: IDS.bracket }, a: { instance: null }, b: { instance: null } }]);
    expect(blocks()[0]).toEqual([["Distance", "0.4724\u00a0in"], ["Plane to plane", "0.4724\u00a0in"], ["Angle", "0°"]]);
  });
});
