import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BRACKET, open, PIN } from "../../../../test/support/assembly";
import { enter, noteAt } from "../../../../test/support/details";
import { holdBack, press } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { IDS } from "../../../dev/sample";
import type { InterferenceReport, Project, TooClose } from "../../../shared/contract";
import { selection } from "../../../shared/state/selection";
import { enterProject, leaveProject } from "../../../shared/state/session";

const FIELD = "Also list parts closer than";
const BOTH = "Bracket plate 1 and Pin block 1";

/** The block stands on the plate in the sample. */
const liftedBy = (height: number) => (project: Project) => {
  const pin = project.assemblies[0]?.instances.find(({ id }) => id === IDS.pinInstance);
  if (pin) pin.placement.translation[2] += height;
};

const apart = (distance: number): TooClose => ({
  a: BRACKET,
  a_component: null,
  b: PIN,
  b_component: null,
  distance,
  points: [[40, 25, 12], [40, 25, 12 + distance]],
});

const report = (...too_close: TooClose[]): InterferenceReport => ({
  overlaps: [],
  too_close,
  unknown_heights: [],
  uncertain_heights: [],
  boxes: [],
  without_body: {},
});

const askedFor = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "query_interference").map(({ args }) => args.gap);
const texts = () => [...screen.getByRole("region", { name: "Interference" }).querySelectorAll("p.ui-empty")].map(({ textContent }) => textContent);
const rows = () => screen.queryAllByRole("row").map(({ children }) => [...children].map(({ textContent }) => textContent));
const field = () => screen.getByLabelText<HTMLInputElement>(FIELD);

async function check(): Promise<void> {
  press("Interference");
  await settle();
  await settle();
}

describe("T-PANEL-71 parts that are too close", () => {
  it("T-PANEL-71 are listed below a length that is entered, and not before", async () => {
    const fake = await open(liftedBy(0.25));
    await check();
    expect([field().value, field().placeholder, rows(), texts()]).toEqual(["", "Off", [], ["No parts overlap."]]);
    await enter(FIELD, "0.5");
    expect(rows()).toEqual([["Too close", "Distance"], [BOTH, "0.25\u00a0mm"]]);
    expect(texts()).toEqual(["No parts overlap. 1 pair is closer than 0.5\u00a0mm."]);
    await enter(FIELD, "0.2");
    expect([rows(), texts()]).toEqual([[], ["No parts overlap. No gaps below 0.2\u00a0mm."]]);
    await enter(FIELD, "");
    expect([rows(), texts()]).toEqual([[], ["No parts overlap."]]);
    expect(askedFor(fake)).toEqual([0, 0.5, 0.2, 0]);
  });

  it("T-PANEL-71 do not include what touches", async () => {
    await open();
    await check();
    await enter(FIELD, "0.5");
    expect(texts()).toEqual(["No parts overlap. No gaps below 0.5\u00a0mm."]);
  });

  it("T-PANEL-71 are listed as the app sorts them, below what overlaps", async () => {
    const fake = await open();
    const overlap = { a: BRACKET, a_component: null, b: PIN, b_component: null, volume: 2 };
    fake.on("query_interference", () => ({ ...report(apart(0.01234), { ...apart(3), a: PIN, b: BRACKET }), overlaps: [overlap] }));
    await check();
    await enter(FIELD, "5");
    expect(rows()).toEqual([
      ["Parts", "Overlap"],
      [BOTH, "2\u00a0mm³"],
      ["Too close", "Distance"],
      [BOTH, "0.012\u00a0mm"],
      ["Pin block 1 and Bracket plate 1", "3\u00a0mm"],
    ]);
    expect(texts()).toEqual(["1 pair overlaps. 2 pairs are closer than 5\u00a0mm."]);
  });

  it.each(["10.1", "-1"])("T-PANEL-71 are not looked for within %s mm", async (length) => {
    const fake = await open();
    await check();
    await enter(FIELD, length);
    expect(noteAt(FIELD)).toBe("Enter a length up to 10\u00a0mm.");
    expect(askedFor(fake)).toEqual([0]);
    await enter(FIELD, "10");
    expect(askedFor(fake)).toEqual([0, 10]);
  });

  it("T-PANEL-71 are looked for within the same length again, until the project is closed", async () => {
    const fake = await open();
    await check();
    await enter(FIELD, "0.5");
    press("Close interference");
    await check();
    expect([askedFor(fake), field().value]).toEqual([[0, 0.5, 0.5], "0.5"]);
    act(leaveProject);
    await act(() => enterProject(fake.info!));
    await check();
    expect([askedFor(fake).at(-1), field().value]).toEqual([0, ""]);
  });

  it("T-PANEL-71 are never those of an earlier length", async () => {
    const fake = await open();
    const next = holdBack(fake, "query_interference", ({ gap }) => report(...(gap === 0.5 ? [apart(0.25)] : [])));
    press("Interference");
    await enter(FIELD, "0.5");
    await enter(FIELD, "0.2");
    await next();
    await next();
    expect([rows(), texts()]).toEqual([[], ["Checking…"]]);
    await next();
    expect(texts()).toEqual(["No parts overlap. No gaps below 0.2\u00a0mm."]);
  });

  it("T-PANEL-71 are both selected at a click", async () => {
    await open(liftedBy(0.25));
    await check();
    await enter(FIELD, "0.5");
    const row = () => screen.getByRole("button", { name: BOTH });
    expect(row().getAttribute("aria-current")).toBe("false");
    press(BOTH);
    const things = [BRACKET, PIN].map((instance) => ({ instance, item: null }));
    expect(selection.get()).toMatchObject({ pair: things, component: null, shapes: [], feature: null });
    expect(row().getAttribute("aria-current")).toBe("true");
  });
});
