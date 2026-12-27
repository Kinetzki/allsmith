import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ITEMS } from "../../../../test/support/electronics";
import { facts, fields } from "../../../../test/support/flat";
import { press, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { correct, have, openPart, reasonAt } from "../../../../test/support/projectPart";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { footprint, pad, pin, sourceOf, symbol, unit } from "../../../dev/library";
import { id } from "../../../dev/sample";
import type { Command, Project } from "../../../shared/contract";
import type { ProjectItem } from "../../../shared/model/projectItems";
import { workspace } from "../../../shared/state/workspace";

const RESISTOR = { type: "symbol", id: ITEMS.resistorSymbol } as const;
const R_0603 = { type: "footprint", id: ITEMS.resistorFootprint } as const;
const REGULATOR = { type: "symbol", id: id(591) } as const;
const HOUSING = { type: "footprint", id: id(592) } as const;

const TEXTS = { prefix: "R", value: "Resistor", description: "", datasheet: "" };
const WITHOUT_MODEL = { simulation_model: null, models_differ: false, model_of_old_value: false };

/** A symbol that the user imported, with the footprint that it proposes. Nothing uses them yet. */
const withOwnParts = (project: Project) => {
  const regulator = symbol("Own:MCP1700", "Regulator", [unit([pin("1", "GND", "power_input", [0, 0], 90)])], {
    footprint: "Own:SOT-23",
  });
  have({ type: "symbol", symbol: regulator }, REGULATOR.id)(project);
  have({ type: "footprint", footprint: footprint("Own:SOT-23", "Housing", [pad("1", 0, 0, [1, 1])]) }, HOUSING.id)(project);
};

const usage = () => screen.getByText(/The library stays as it is\.$/).textContent;
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const added = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "library_add").map(({ args }) => args);

describe("the texts of a symbol or footprint", () => {
  it("are those of the project's copy", async () => {
    await openPart(RESISTOR);
    expect(screen.getByRole("region", { name: "Symbol Resistor" })).toBeDefined();
    expect(fields()).toEqual([["Prefix", "R"], ["Value", "Resistor"], ["Description", ""], ["Data sheet", ""]]);
    expect(facts()).toEqual([["Comes from", "Device:Resistor"], ["Proposes", "No footprint"]]);
  });

  it.each([
    ["Prefix", "RN", { prefix: "RN" }, "Change prefix of symbol"],
    ["Value", "10k", { value: "10k" }, "Change value of symbol"],
    ["Description", "Thick film", { description: "Thick film" }, "Change description of symbol"],
    ["Data sheet", "https://example.com/r.pdf", { datasheet: "https://example.com/r.pdf" }, "Change datasheet of symbol"],
  ])("send the %s of a symbol together with the others", async (label, text, change, step) => {
    const { fake } = await openPart(RESISTOR);
    await correct(label, text);
    expect(fake.applied).toEqual([
      {
        commands: [{ type: "edit_symbol", symbol: ITEMS.resistorSymbol, edits: [{ type: "set_texts", ...TEXTS, ...change }] }],
        label: step,
      },
    ]);
  });

  it.each<[string, string, Extract<Command, { type: "edit_footprint" }>["edits"][number]]>([
    ["Height", "1.2", { type: "set_height", height: 1.2 }],
    ["Height", "50 mil", { type: "set_height", height: 1.27 }],
    ["Height", "0", { type: "set_height", height: 0 }],
    ["Description", "0603, by hand", { type: "set_description", description: "0603, by hand" }],
  ])("send the %s of a footprint as %s", async (label, text, change) => {
    const { fake } = await openPart(R_0603);
    await correct(label, text);
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "edit_footprint", footprint: ITEMS.resistorFootprint, edits: [change] }],
    ]);
  });

  it("forget a height that is taken out of its field", async () => {
    const { fake } = await openPart(R_0603, ({ footprints: [first] }) => {
      if (first) first.height = 0.55;
    });
    expect(fields()[0]).toEqual(["Height", "0.55"]);
    await correct("Height", "");
    expect(fake.project.footprints[0]?.height).toBeNull();
  });

  it("show at the field why it is refused", async () => {
    const { fake } = await openPart(R_0603);
    await correct("Height", "tall");
    expect(reasonAt("Height")).toBe("Enter a length such as 12.5 or 1/2 in.");
    expect(fake.applied).toEqual([]);
    await correct("Height", "1001");
    expect(reasonAt("Height")).toBe("Must be from 0 to 1000 mm.");
  });
});

describe("who follows a correction", () => {
  const manyResistors = ({ circuits: [circuit] }: Project) => {
    const [first] = circuit?.components ?? [];
    if (first) circuit?.components.push(...[21, 22, 23].map((number) => ({ ...first, id: id(700 + number), reference: `R${number}` })));
  };

  it.each<[string, ProjectItem, ((project: Project) => void) | undefined, string]>([
    ["three components", RESISTOR, undefined, "Used by R1, R2 and R10. All of them follow this correction. "],
    ["many", RESISTOR, manyResistors, "Used by R1, R2 and 4 more. All of them follow this correction. "],
    ["two of a footprint", R_0603, undefined, "Used by R1 and R10. All of them follow this correction. "],
    ["a loose footprint", { type: "footprint", id: ITEMS.holeFootprint }, undefined, "Used by H1. It follows this correction. "],
    ["a supply", { type: "symbol", id: ITEMS.groundSymbol }, undefined, "Used by GND. It follows this correction. "],
    ["nobody", REGULATOR, withOwnParts, "Nothing in the project uses it. "],
  ])("is told for %s", async (_, item, prepare, sentence) => {
    await openPart(item, prepare);
    expect(usage()).toBe(`${sentence}The library stays as it is.`);
  });
});

describe("T-LIBRARYUI-03 own parts", () => {
  it("T-LIBRARYUI-03 are in the own library after a click", async () => {
    const { fake, onAdded } = await openPart(RESISTOR);
    await submit("Add to own library");
    expect(added(fake)).toEqual([{ part: { type: "symbol", symbol: ITEMS.resistorSymbol }, replace: false }]);
    expect(onAdded.mock.calls).toEqual([[{ names: ["Own:Resistor"], ...WITHOUT_MODEL }]]);
    expect(fake.library.own.map(sourceOf)).toEqual(["Own:Resistor"]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("T-LIBRARYUI-03 take their own footprint along, and both are named", async () => {
    const { fake, onAdded } = await openPart(REGULATOR, withOwnParts);
    await submit("Add to own library");
    expect(onAdded.mock.calls).toEqual([[{ names: ["Own:MCP1700", "Own:SOT-23"], ...WITHOUT_MODEL }]]);
    expect(fake.library.own.map(sourceOf)).toEqual(["Own:MCP1700", "Own:SOT-23"]);
  });

  it("T-LIBRARYUI-03 replace a file only after a question", async () => {
    const { fake, onAdded } = await openPart(RESISTOR);
    await submit("Add to own library");
    await correct("Description", "Better");
    const isBetter = () => fake.library.own.map((item) => item.type === "symbol" && item.symbol.description);

    await submit("Add to own library");
    const dialog = screen.getByRole("dialog");
    expect(dialog.textContent).toContain("Your library already has a part Own:Resistor. Replace it?");
    expect(document.activeElement?.textContent).toBe("Cancel");
    press("Cancel");
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(isBetter()).toEqual([""]);
    expect(added(fake).map(({ replace }) => replace)).toEqual([false, false]);

    await submit("Add to own library");
    await submit("Replace");
    expect(added(fake).map(({ replace }) => replace)).toEqual([false, false, false, true]);
    expect(isBetter()).toEqual(["Better"]);
    expect(onAdded).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("T-LIBRARYUI-03 stay out of a library that cannot be written, which is said", async () => {
    const { fake, onAdded, onFailure } = await openPart(RESISTOR);
    fake.refuse("library_add", { code: "SAVE_FAILED", message: "the folder cannot be written" });
    await submit("Add to own library");
    expect(onFailure.mock.calls.map(([{ message }]) => message)).toEqual(["The folder cannot be written."]);
    expect(onAdded).not.toHaveBeenCalled();
    expect(button("Add to own library").disabled).toBe(false);
  });
});

describe("a part that nothing uses", () => {
  it("can be deleted, and then something else is open", async () => {
    const { fake } = await openPart(HOUSING, withOwnParts);
    expect(button("Delete").title).toBe("Delete from the project");
    await submit("Delete");
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[{ type: "delete_footprint", footprint: HOUSING.id }]]);
    expect(workspace.get().document).toMatchObject({ type: "board" });
  });

  it("is the only one that can", async () => {
    await openPart(RESISTOR);
    const { disabled, title } = button("Delete");
    expect({ disabled, title }).toEqual({ disabled: true, title: "Still used by R1, R2 and R10" });
  });
});
