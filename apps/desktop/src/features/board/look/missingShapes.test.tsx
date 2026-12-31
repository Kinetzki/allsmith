import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { R1 } from "../../../../test/support/boardPage";
import { ITEMS } from "../../../../test/support/electronics";
import { press, submit } from "../../../../test/support/form";
import { openInSpace } from "../../../../test/support/inSpace";
import { settle } from "../../../../test/support/open";
import { NARROW, shapesIn, similar, WIDE } from "../../../../test/support/ownShapes";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { itemSelection } from "../../../shared/state/itemSelection";

const USE_ALL = "Use similar shapes";
const list = () => screen.getByRole("region", { name: "Missing 3D shapes" });
const line = () => screen.queryByRole("button", { name: "Show the list" })?.parentElement?.querySelector("p")?.textContent;
const used = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "exchange_use_similar").map(({ args }) => args);

/** The resistors of the sample, for which KiCad has similar shapes, and the list of what is missing. */
async function openList(...parts: ReturnType<typeof similar>[]) {
  const opened = await openInSpace();
  const { shapes } = opened.fake;
  shapes.similar.set(ITEMS.resistorFootprint, parts);
  for (const [name, height] of [[NARROW, 0.55], [WIDE, 1.1]] as const) shapes.heights.set(name, height);
  press("Show the list");
  await settle();
  await settle();
  return opened;
}

describe("T-BOARDUI-25 the list of what is missing", () => {
  it("T-BOARDUI-25 has the height, a file and similar shapes for each footprint, and selects what is clicked", async () => {
    await openList();
    for (const name of ["R_0603", "MountingHole"]) {
      const kind = within(within(list()).getByRole("group", { name }));
      expect(kind.getByLabelText("Height")).toBeDefined();
      for (const name of ["Choose a file…", "Similar shapes…"]) expect(kind.getByRole("button", { name })).toBeDefined();
    }
    fireEvent.click(within(list()).getByRole("button", { name: "R1" }));
    await settle();
    expect(itemSelection.get().selected).toEqual([R1]);
  });

  it("T-BOARDUI-25 gives all that differ only below their shape at once", async () => {
    const { fake } = await openList(similar(NARROW, true), similar(WIDE, false));
    expect(list().textContent).toContain("KiCad has the 3D shape of a part that differs only in the pad below for 1 footprint.");
    await submit(USE_ALL);
    await settle();
    await settle();
    expect(used(fake)).toEqual([{ footprints: [ITEMS.resistorFootprint], like: null }]);
    expect(shapesIn(fake).map(({ file }) => file)).toEqual(["Resistor_SMD.3dshapes/R_Narrow.step"]);
    expect(screen.queryByRole("button", { name: USE_ALL })).toBeNull();
    expect(line()).toMatch(/has no 3D shape\. \d+ components? (has|have) the 3D shape of a similar part\./);
    expect(list().textContent).toContain("The 3D shape of a similar part stands in for it.");
    const height = within(within(list()).getByRole("group", { name: "R_0603" })).getByLabelText("Height");
    fireEvent.change(height, { target: { value: "0.6" } });
    fireEvent.keyDown(height, { key: "Enter" });
    await settle();
    await settle();
    expect(line()).not.toContain("similar");
  });

  it.each([
    ["none is similar", []],
    ["somebody has to look at them first", [similar(WIDE, false)]],
  ])("T-BOARDUI-25 has no button for all when %s", async (_, parts) => {
    await openList(...parts);
    expect(screen.queryByRole("button", { name: USE_ALL })).toBeNull();
  });

  it("T-BOARDUI-25 says so when none is as high as somebody has entered", async () => {
    const { fake } = await openList(similar(NARROW, true));
    fake.on("exchange_use_similar", () => ({ revision: fake.revision, changed: [], problems: [], warnings: [] }));
    await submit(USE_ALL);
    await settle();
    expect(list().textContent).toContain("None is as high as somebody has entered. They can be chosen one by one.");
  });
});
