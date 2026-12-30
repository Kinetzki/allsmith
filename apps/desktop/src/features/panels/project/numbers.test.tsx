import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { doubleClick, fill, press, submit, turnTo } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import { IDS } from "../../../dev/sample";
import type { NamedNumber, Project } from "../../../shared/contract";
import { ModeTabs } from "./ModeTabs";
import { ProjectBrowser } from "./ProjectBrowser";

const NUMBERS: NamedNumber[] = [
  { name: "wall", formula: "2", value: 2, note: "Of every box" },
  { name: "gap", formula: "wall / 3", value: 2 / 3 },
  { name: "half", formula: "1/2 in", value: 12.7 },
];

const withNumbers = (project: Project) => {
  project.numbers = structuredClone(NUMBERS);
  const plate = project.parts[0]?.features.find(({ id }) => id === IDS.plate);
  if (plate) plate.formulas = { distance: "wall * 6" };
};

async function open(prepare: (project: Project) => void = withNumbers) {
  const fake = await openSample(prepare);
  render(
    <>
      <ModeTabs />
      <ProjectBrowser />
    </>,
  );
  await settle();
  return fake;
}

const section = () => within(screen.getByRole("region", { name: "Numbers" }));
const lines = () =>
  [...screen.getByRole("region", { name: "Numbers" }).querySelectorAll(".pn-line")].map((line) =>
    [...line.querySelectorAll(".pn-row span, .pn-formula, .pn-result")].map(({ textContent }) => textContent).join(" "),
  );
const row = (name: string) => section().getByRole("button", { name });
const sent = (fake: Awaited<ReturnType<typeof open>>) =>
  fake.applied.map(({ commands: [command] }) => command?.type === "edit_numbers" && command.edits);
const errors = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);

describe("T-PANEL-61 the list of numbers", () => {
  it("T-PANEL-61 shows each with its formula and result, under the parts only", async () => {
    await open();
    expect(lines()).toEqual(["wall 2", "gap = wall / 3 0.6667", "half = 1/2 in 12.7"]);
    expect(section().getByText("Of every box")).toBeDefined();
    press("Hide numbers");
    expect(lines()).toEqual([]);
    for (const mode of ["Assemblies", "Drawings", "Circuits", "Boards"] as const) {
      await turnTo(mode);
      expect(screen.queryByRole("region", { name: "Numbers" })).toBeNull();
    }
  });

  it("T-PANEL-61 says what numbers are for while there are none, and is out of the way until then", async () => {
    await open(() => undefined);
    expect(section().queryByText(/^Give a number a name/)).toBeNull();
    press("Show numbers");
    expect(section().getByText(/^Give a number a name/)).toBeDefined();
    press("New number");
    expect(section().queryByText(/^Give a number a name/)).toBeNull();
    press("Cancel");
    expect(section().getByText(/^Give a number a name/)).toBeDefined();
  });

  it("T-PANEL-61 adds one, whose result stands beside it before it is saved", async () => {
    const fake = await open();
    press("New number");
    fill("Name", "lid");
    fill("Value", "wall + gap");
    expect(input("Value").parentElement?.querySelector("output")?.textContent).toBe("2.6667");
    fill("Note", "How thick the lid is");
    fireEvent.submit(input("Value"));
    await settle();
    expect(sent(fake)).toEqual([
      [{ type: "set", name: "lid", formula: "wall + gap", note: "How thick the lid is" }],
    ]);
    expect(lines().at(-1)).toBe("lid = wall + gap 2.6667");
    expect(screen.queryByRole("form")).toBeNull();
  });

  it("T-PANEL-61 changes one in place, and everything that follows shows its new result", async () => {
    const fake = await open();
    fireEvent.click(row("wall"));
    expect([input("Value").value, input("Note").value]).toEqual(["2", "Of every box"]);
    fill("Value", "= 3 mm");
    await submit("Apply");
    expect(sent(fake)).toEqual([[{ type: "set", name: "wall", formula: "3 mm", note: "Of every box" }]]);
    expect(lines().slice(0, 2)).toEqual(["wall = 3 mm 3", "gap = wall / 3 1"]);
    const plate = fake.project.parts[0]?.features.find(({ id }) => id === IDS.plate);
    expect(plate?.kind).toMatchObject({ distance: 18 });
  });

  it("T-PANEL-61 renames one, and the formulas go along", async () => {
    const fake = await open();
    press("Rename wall");
    const field = screen.getByRole("textbox", { name: "New name for wall" });
    fireEvent.change(field, { target: { value: "side" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    expect(sent(fake)).toEqual([[{ type: "rename", name: "wall", to: "side" }]]);
    expect(lines().slice(0, 2)).toEqual(["side 2", "gap = side / 3 0.6667"]);
  });

  it("T-PANEL-61 deletes one at a double click, although the next one has moved up by then", async () => {
    const fake = await open((project) => {
      project.numbers = ["a", "b", "c"].map((name) => ({ name, formula: "1", value: 1 }));
    });
    await doubleClick(() => section().getAllByRole("button", { name: /^Delete / })[0]);
    expect([sent(fake), lines()]).toEqual([[[{ type: "delete", name: "a" }]], ["b 1", "c 1"]]);
  });

  it("T-PANEL-61 says at its line why one that is used stays", async () => {
    await open();
    await submit("Delete wall");
    const item = row("wall").closest("li");
    expect(item && within(item).getByRole("alert").textContent).toBe("The number is still used by gap, Plate.");
    expect(errors()).toHaveLength(1);
    expect(lines()).toHaveLength(3);
  });

  it("T-PANEL-61 shows what is wrong at its field and sends nothing", async () => {
    const fake = await open();
    press("New number");
    await submit("Add");
    expect(errors()).toEqual(["Enter a name.", "Enter a formula."]);
    fill("Name", "wall");
    fill("Value", "2 *");
    await submit("Add");
    expect(errors()).toEqual(["There is a number called wall already.", "The formula ends too early."]);
    expect(sent(fake)).toEqual([]);
  });

  it.each([
    ["edits[0].name", "Name"],
    ["numbers.lid", "Value"],
  ])("T-PANEL-61 shows a refused %s at its field", async (field, label) => {
    const fake = await open();
    press("New number");
    fill("Name", "lid");
    fill("Value", "2");
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: `invalid value for ${field}: must be another one`,
      details: { field },
    });
    await submit("Add");
    expect(input(label).getAttribute("aria-invalid")).toBe("true");
    expect(errors()).toEqual(["Must be another one."]);
  });

  it("T-PANEL-61 shows a step that a new number breaks, and keeps the form", async () => {
    const fake = await open();
    fireEvent.click(row("wall"));
    fill("Value", "200");
    fake.refuse("change_apply", { code: "BUILD_FAILED", message: "Fillet 1: the radius is too large" });
    await submit("Apply");
    expect(errors()).toEqual(["Fillet 1: the radius is too large."]);
    expect(input("Value").value).toBe("200");
    fireEvent.keyDown(input("Value"), { key: "Escape" });
    expect(screen.queryByLabelText("Value")).toBeNull();
  });

  it("T-PANEL-61 shows what an agent does to them", async () => {
    const fake = await open(() => undefined);
    await changeAs(fake, "agent", [{ type: "edit_numbers", edits: [{ type: "set", name: "wall", formula: "2" }] }]);
    expect(lines()).toEqual(["wall 2"]);
  });
});

const input = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
