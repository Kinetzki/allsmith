import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt, reasons } from "../../../../test/support/details";
import { fill, holdBackChanges, press } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { choice, chosen, input, open, optionsOf } from "../../../../test/support/partForm";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { IDS } from "../../../dev/sample";
import type { Material } from "../../../shared/contract";

const STEEL: Material = { name: "Steel", density: 7850 };
const RED = "#c8352b";

const section = () => screen.getByRole("region", { name: "Color and material" });
const facts = () =>
  [...section().querySelectorAll("dt")].map((name) => [name.textContent, name.nextElementSibling?.textContent]);
const hints = () => [...section().querySelectorAll("p.ui-empty")].map(({ textContent }) => textContent);
const swatch = (name: string) => within(section()).getByRole("button", { name });
const chosenColors = () => within(section()).getAllByRole("button", { pressed: true }).map(({ title }) => title);
const own = () => within(section()).queryByRole("form");

/** What the project knows of the part, without what is not set. */
const look = ({ project }: FakeBackend) => {
  const { color, material } = project.parts[0]!;
  return { ...(color && { color }), ...(material && { material }) };
};

async function choose(material: string): Promise<void> {
  fill("Material", material);
  await settle();
  await settle();
}

const setByAgent = (fake: FakeBackend, color: string | null, material: Material | null) =>
  changeAs(fake, "agent", [{ type: "set_part_look", part: IDS.bracket, color, material }]);

describe("T-PANEL-70 the material of a part", () => {
  it("T-PANEL-70 tells what the part weighs and where it balances, until it is taken away", async () => {
    const fake = await open();
    expect([chosen("Material"), noteAt("Material"), facts(), hints()]).toEqual([
      "Not set",
      null,
      [],
      ["With a material, its weight is shown here."],
    ]);
    await choose("Steel");
    expect(look(fake)).toEqual({ material: STEEL });
    expect([chosen("Material"), noteAt("Material"), hints()]).toEqual(["Steel", "7.85\u00a0g/cm³", []]);
    const [weight, center] = facts();
    expect([weight?.[0], center?.[0], center?.[1]]).toEqual(["Weight", "Center of mass", expect.stringMatching(/^[\d.]+, [\d.]+, [\d.]+\u00a0mm$/)]);

    await choose("PLA");
    expect(hints()).toEqual(["This is the weight of a solid part. A print with a filling is lighter."]);
    const inGrams = (shown: string | null | undefined) => Number.parseFloat(shown ?? "") * (shown?.endsWith("kg") ? 1000 : 1);
    expect(inGrams(facts()[0]?.[1]) / inGrams(weight?.[1])).toBeCloseTo(1240 / 7850, 3);
    await choose("Not set");
    expect([look(fake), facts(), hints()]).toEqual([{}, [], ["With a material, its weight is shown here."]]);
  });

  it("T-PANEL-70 is chosen from groups", async () => {
    await open();
    const groups = [...choice("Material").querySelectorAll("optgroup")].map(({ label }) => label);
    expect(groups).toEqual(["Metals", "For 3D printing", "Others", "Your own"]);
    expect(optionsOf("Material").slice(0, 3)).toEqual(["Not set", "Steel", "Stainless steel"]);
    expect(optionsOf("Material").at(-1)).toBe("Another one…");
  });

  it("T-PANEL-70 can be one of the user's own", async () => {
    const fake = await open();
    await choose("Another one…");
    expect(look(fake)).toEqual({});
    press("Use it");
    expect(reasons()).toEqual(["Enter a name.", "Enter a density such as 1.24 g/cm³."]);
    fill("Name", " Cork ");
    fill("Density", "0,24");
    fireEvent.blur(input("Density"));
    press("Use it");
    expect(reasons()).toEqual(["Enter a number such as 1.24."]);
    fill("Density", "0.24 g/cm³");
    press("Use it");
    await settle();
    await settle();
    expect([own(), look(fake)]).toEqual([null, { material: { name: "Cork", density: 240 } }]);
    expect([chosen("Material"), noteAt("Material"), facts().length]).toEqual(["Cork", "0.24\u00a0g/cm³", 2]);

    await choose("Another one…");
    expect([input("Name").value, input("Density").value]).toEqual(["Cork", "0.24 g/cm³"]);
    fill("Name", "Rubber");
    fireEvent.keyDown(input("Name"), { key: "Escape" });
    expect([own(), chosen("Material")]).toEqual([null, "Cork"]);
    await choose("Steel");
    expect([look(fake), optionsOf("Material").includes("Cork")]).toEqual([{ material: STEEL }, false]);
  });

  it("T-PANEL-70 counts as the user's own when only its name is in the list", async () => {
    await setByAgent(await open(), null, { name: "Steel", density: 7700 });
    expect([choice("Material").selectedOptions[0]?.parentElement, noteAt("Material")]).toEqual([
      expect.objectContaining({ label: "Your own" }),
      "7.7\u00a0g/cm³",
    ]);
  });

  it("T-PANEL-70 stays being entered while an agent changes the part", async () => {
    const fake = await open();
    await choose("Another one…");
    fill("Name", "Cork");
    await setByAgent(fake, RED, null);
    expect([input("Name").value, look(fake)]).toEqual(["Cork", { color: RED }]);
  });

  it("T-PANEL-70 says why it was refused", async () => {
    const fake = await open();
    fake.refuse("change_apply", { code: "KERNEL_CRASH", message: "the geometry kernel crashed" });
    await choose("Steel");
    expect([chosen("Material"), reasons()]).toEqual(["Not set", [expect.stringContaining("geometry kernel crashed")]]);
  });
});

describe("T-PANEL-70 the color of a part", () => {
  const picker = () => screen.getByLabelText<HTMLInputElement>("Another color");

  it("T-PANEL-70 is one click away, and so is having none", async () => {
    const fake = await open();
    expect(chosenColors()).toEqual(["No color"]);
    fireEvent.click(swatch("Red"));
    await settle();
    expect([look(fake), chosenColors()]).toEqual([{ color: RED }, ["Red"]]);
    fireEvent.click(swatch("No color"));
    await settle();
    expect([look(fake), chosenColors()]).toEqual([{}, ["No color"]]);
  });

  it("T-PANEL-70 can be any other one, and only the last one that is tried is kept", async () => {
    const fake = await open();
    const before = fake.calls.length;
    for (const tried of ["#102030", "#405060"]) fireEvent.input(picker(), { target: { value: tried } });
    await settle();
    expect([picker().value, fake.calls.length]).toEqual(["#405060", before]);
    act(() => void picker().dispatchEvent(new Event("change", { bubbles: true })));
    await settle();
    expect([look(fake), within(section()).queryAllByRole("button", { pressed: true })]).toEqual([{ color: "#405060" }, []]);
    expect(picker().closest("label")?.className).toContain("pn-chosen");
  });

  it("T-PANEL-70 and a material that are chosen one right after the other are both kept", async () => {
    const fake = await open();
    const next = holdBackChanges(fake);
    fireEvent.click(swatch("Red"));
    fill("Material", "Steel");
    await next();
    await next();
    expect(look(fake)).toEqual({ color: RED, material: STEEL });
    fireEvent.click(swatch("Red"));
    await settle();
    expect(fake.calls.filter(({ command }) => command === "change_apply")).toHaveLength(2);
  });
});
