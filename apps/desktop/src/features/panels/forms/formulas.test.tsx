import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, submit } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { changeAs } from "../../../../test/support/open";
import { edit, input, open, start } from "../../../../test/support/partForm";
import { IDS } from "../../../dev/sample";
import type { Feature } from "../../../shared/contract";
import { workspace } from "../../../shared/state/workspace";

async function openWithNumbers(units: "millimeters" | "inches" = "millimeters", ...more: Feature[]) {
  const fake = await open(units, ...more);
  const set = (name: string, formula: string) => ({ type: "set", name, formula }) as const;
  const edits = [set("wall", "2"), set("wall_2", "wall + 1"), set("gap", "0.3")];
  await changeAs(fake, "agent", [{ type: "edit_numbers", edits }]);
  fake.applied.length = 0;
  return fake;
}

/** A field in which somebody works, so that it hears of Escape and of being left. */
function type(label: string, text: string): HTMLInputElement {
  const field = input(label);
  field.focus();
  fireEvent.change(field, { target: { value: text } });
  return field;
}

const resultOf = (label: string) => input(label).parentElement?.querySelector("output")?.textContent;
const errors = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);
const names = () =>
  [...document.querySelectorAll('[role="listbox"] [role="option"]')].map((option) => option.firstElementChild?.textContent);
const key = (label: string, name: string) => fireEvent.keyDown(input(label), { key: name });
const sent = (fake: Awaited<ReturnType<typeof open>>) => fake.applied.map(({ commands }) => readable(commands)[0]);

describe("T-PANEL-62 formulas in number fields", () => {
  it("T-PANEL-62 shows the result beside the formula and sends both", async () => {
    const fake = await openWithNumbers();
    start("extrude");
    type("Distance", "= wall * 4");
    expect([resultOf("Distance"), errors()]).toEqual(["8\u00a0mm", []]);
    await submit("Add");
    expect(sent(fake)).toMatchObject([
      { type: "add_feature", feature: { kind: { distance: 8 }, formulas: { distance: "wall * 4" } } },
    ]);
  });

  it("T-PANEL-62 says below the field what is wrong, but not while something is still to come", async () => {
    const fake = await openWithNumbers();
    start("extrude");
    for (const unfinished of ["=", "= wall *", "= (wall"]) {
      type("Distance", unfinished);
      expect([errors(), resultOf("Distance")]).toEqual([[], ""]);
    }
    type("Distance", "= walls");
    expect(errors()).toEqual(['There is no number called "walls".']);
    type("Distance", "= wall *");
    await submit("Add");
    expect([errors(), sent(fake)]).toEqual([["The formula ends too early."], []]);
    type("Distance", "= wall * 2");
    fireEvent.blur(input("Distance"));
    expect(errors()).toEqual([]);
  });

  it("T-PANEL-62 begins with the formula that a step has, and keeps it when another number is changed", async () => {
    const fake = await openWithNumbers();
    start("hole");
    fill("Depth", "To a depth");
    type("Hole depth", "= wall_2");
    fill("Head", "Countersink");
    type("Head diameter", "= 4 * wall");
    type("Head angle", "= 45 * 2");
    expect(resultOf("Head angle")).toBe("90°");
    await submit("Add");
    const formulas = { "depth.depth": "wall_2", "style.diameter": "4 * wall", "style.angle": "45 * 2" };
    const depth = { type: "blind", depth: 3 };
    const style = { type: "countersink", diameter: 8, angle: 90 };
    expect(sent(fake)).toMatchObject([{ feature: { kind: { depth, style }, formulas } }]);

    edit(fake.project.parts[0]?.features.at(-1)?.id ?? "");
    expect(["Hole depth", "Head diameter", "Head angle"].map((label) => input(label).value)).toEqual([
      "= wall_2",
      "= 4 * wall",
      "= 45 * 2",
    ]);
    fill("Diameter", "6");
    fill("Depth", "Through everything");
    await submit("Apply");
    const { "depth.depth": _, ...left } = formulas;
    expect(sent(fake).at(-1)).toMatchObject({ type: "edit_feature", kind: { diameter: 6, style }, formulas: left });
  });

  it("T-PANEL-62 ends the formula when a plain number is typed", async () => {
    const fake = await openWithNumbers();
    start("extrude");
    type("Distance", "= wall");
    await submit("Add");
    edit(fake.project.parts[0]?.features.at(-1)?.id ?? "");
    type("Distance", "2");
    await submit("Apply");
    expect(sent(fake).at(-1)).toMatchObject({ kind: { distance: 2 }, formulas: {} });
    expect(fake.project.parts[0]?.features.at(-1)?.formulas).toBeUndefined();
  });

  it("T-PANEL-62 brings back with Escape what the field had before", async () => {
    const fake = await openWithNumbers();
    edit(IDS.plate);
    type("Distance", "= wall");
    key("Distance", "Escape");
    // The first one only puts the offered names away.
    key("Distance", "Escape");
    expect(input("Distance").value).toBe("12");
    type("Distance", "= gap * 10");
    await submit("Apply");

    edit(IDS.plate);
    type("Distance", "7");
    key("Distance", "Escape");
    expect([input("Distance").value, resultOf("Distance")]).toEqual(["= gap * 10", "3\u00a0mm"]);
    await submit("Apply");
    expect(sent(fake)).toMatchObject([
      { kind: { distance: 3 }, formulas: { distance: "gap * 10" } },
      { kind: { distance: 3 }, formulas: { distance: "gap * 10" } },
    ]);
  });

  it("T-PANEL-62 offers the names while typing, by keyboard and mouse", async () => {
    const fake = await openWithNumbers();
    start("extrude");
    type("Distance", "=");
    expect(names()).toEqual(["wall", "wall_2", "gap"]);
    type("Distance", "= 2 * W");
    expect(names()).toEqual(["wall", "wall_2"]);
    key("Distance", "ArrowDown");
    key("Distance", "ArrowDown");
    const chosen = within(screen.getByRole("listbox")).getByRole("option", { selected: true });
    expect(input("Distance").getAttribute("aria-activedescendant")).toBe(chosen.id);
    key("Distance", "Enter");
    expect([input("Distance").value, names(), resultOf("Distance")]).toEqual(["= 2 * wall_2", [], "6\u00a0mm"]);

    type("Distance", "= g");
    fireEvent.click(within(screen.getByRole("listbox")).getByRole("option"));
    expect(input("Distance").value).toBe("= gap");
    for (const text of ["12", "= 2 mm", "= 3 * 2", "= gap"]) {
      type("Distance", text);
      expect(names()).toEqual([]);
    }
    expect([sent(fake), workspace.get().task.type]).toEqual([[], "add_feature"]);
  });

  it("T-PANEL-62 puts a name into the middle of a formula and leaves the caret behind it", async () => {
    await openWithNumbers();
    start("extrude");
    // A change through a test leaves the caret at the end, where a person would have it behind the letter.
    const field = input("Distance");
    field.focus();
    fireEvent.change(field, { target: { value: "= ga * 3", selectionStart: 3, selectionEnd: 3 } });
    fireEvent.click(within(screen.getByRole("listbox")).getByRole("option"));
    expect([field.value, field.selectionStart, resultOf("Distance")]).toEqual(["= gap * 3", 5, "0.9\u00a0mm"]);
  });

  it("T-PANEL-62 takes whole numbers for a count, and formulas for the place of a plane", async () => {
    const fake = await openWithNumbers();
    start("linear_pattern");
    fill("Repeat", "Hole 1");
    type("Count", "= wall_2 / 2");
    expect(errors()).toEqual(["This gives 1.5, which is no whole number."]);
    await submit("Add");
    expect(sent(fake)).toEqual([]);
    type("Count", "= 0.3 / 0.1");
    await submit("Add");
    expect(sent(fake)).toMatchObject([{ feature: { kind: { count: 3 }, formulas: { count: "0.3 / 0.1" } } }]);

    start("mirror");
    fill("Mirror", "Hole 1");
    type("Offset", "= -wall");
    await submit("Add");
    expect(sent(fake).at(-1)).toMatchObject({
      feature: { kind: { plane: { type: "yz", offset: -2 } }, formulas: { "plane.offset": "-wall" } },
    });
  });

  it("T-PANEL-62 reads numbers without a unit as millimetres in a project with inches too", async () => {
    await openWithNumbers("inches");
    start("extrude");
    type("Distance", "= 25.4");
    expect(resultOf("Distance")).toBe("1\u00a0in");
    type("Distance", "= 1/2 in");
    expect(resultOf("Distance")).toBe("0.5\u00a0in");
  });

  it("T-PANEL-62 follows a number that an agent changes while the form is open", async () => {
    const fake = await openWithNumbers();
    start("extrude");
    type("Distance", "= thick");
    expect(errors()).toHaveLength(1);
    await changeAs(fake, "agent", [{ type: "edit_numbers", edits: [{ type: "set", name: "thick", formula: "5" }] }]);
    expect([errors(), resultOf("Distance")]).toEqual([[], "5\u00a0mm"]);
    await submit("Add");
    expect(sent(fake)).toMatchObject([{ feature: { kind: { distance: 5 } } }]);
  });
});
