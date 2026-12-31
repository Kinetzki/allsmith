import { within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { reasons } from "../../../../test/support/details";
import { holdBack, press, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { group, KICAD, NARROW, R_0603, shapesIn, similar, WIDE, withShapes } from "../../../../test/support/ownShapes";
import { openPart } from "../../../../test/support/projectPart";
import type { FakeBackend } from "../../../dev/fakeBackend";

const OPEN = "Similar shapes…";
const list = () => within(group()).queryByRole("list", { name: "Similar shapes" });
const lines = () => [...(list()?.children ?? [])].map((line) => [...line.children].map(({ textContent }) => textContent));
const used = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "exchange_use_similar").map(({ args }) => args);

async function openWith(...parts: ReturnType<typeof similar>[]) {
  const opened = await openPart(R_0603, withShapes(KICAD));
  const { shapes } = opened.fake;
  shapes.similar.set(R_0603.id, parts);
  for (const [name, height] of [[NARROW, 0.55], [WIDE, 1.1]] as const) shapes.heights.set(name, height);
  return opened;
}

const open = async () => {
  press(OPEN);
  await settle();
};

describe("T-LIBRARYUI-09 shapes of similar parts", () => {
  it("T-LIBRARYUI-09 lists them in the order of the app, with their heights as these become known", async () => {
    const { fake } = await openWith(similar(NARROW, true), similar(WIDE, false));
    const answer = holdBack(fake, "query_similar_height", ({ like }) => fake.shapes.heightOf(like as string));
    expect(list()).toBeNull();
    await open();
    expect(lines()).toEqual([
      ["R_Narrowheight …, only the pad below differs", "Use"],
      ["R_Wideheight …", "Use"],
    ]);
    fake.off("query_similar_height");
    await answer();
    await settle();
    expect(lines()).toEqual([
      ["R_Narrow0.55\u00a0mm high, only the pad below differs", "Use"],
      ["R_Wide1.1\u00a0mm high", "Use"],
    ]);
    press(OPEN);
    expect(list()).toBeNull();
  });

  it("T-LIBRARYUI-09 puts the chosen one in the place of the missing one, and says which is in use", async () => {
    const { fake } = await openWith(similar(NARROW, true), similar(WIDE, false));
    await open();
    await submit(`Use the shape of ${WIDE}`);
    await settle();
    expect(used(fake)).toEqual([{ footprints: [R_0603.id], like: WIDE }]);
    expect(shapesIn(fake).map(({ file }) => file)).toEqual(["Resistor_SMD.3dshapes/R_Wide.step"]);
    expect(lines().map((line) => line.at(-1))).toEqual(["Use", "In use"]);
    await submit(`Use the shape of ${NARROW}`);
    await settle();
    expect(shapesIn(fake).map(({ file }) => file)).toEqual(["Resistor_SMD.3dshapes/R_Narrow.step"]);
  });

  it("T-LIBRARYUI-09 says so when there is none, and when a height cannot be read", async () => {
    const { fake } = await openWith();
    await open();
    expect(group().textContent).toMatch(/KiCad has no 3D shape that fits on R_0603/);
    expect(list()).toBeNull();
    press(OPEN);
    const lost = "Resistor_SMD:R_Lost";
    fake.shapes.similar.set(R_0603.id, [similar(lost, false)]);
    await open();
    expect(lines()).toEqual([["R_Lostits height cannot be read", "Use"]]);
  });

  it("T-LIBRARYUI-09 says at the button why one is refused", async () => {
    const { fake } = await openWith(similar(NARROW, true));
    const message = "KiCad's 3D shape R_Narrow.step has no solid in it";
    fake.refuse("exchange_use_similar", { code: "IMPORT_FAILED", message });
    await open();
    await submit(`Use the shape of ${NARROW}`);
    await settle();
    expect(reasons()).toEqual([`${message}.`]);
    expect(shapesIn(fake)).toEqual([KICAD]);
  });
});
