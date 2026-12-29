import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { enter, noteAt, reasons, rows } from "../../../../test/support/details";
import { draftAs, sentEdits, sentLabels, sentSteps, shownCircuit } from "../../../../test/support/drawing";
import { CIRCUIT, ITEMS, pin, symbol } from "../../../../test/support/electronics";
import { click, fields, open } from "../../../../test/support/flat";
import { doubleClick, fill, holdBack, press, submit, tick } from "../../../../test/support/form";
import { isLibraryOpen, takeFromLibrary } from "../../../../test/support/library";
import { mouseOver } from "../../../../test/support/mouse";
import { settle } from "../../../../test/support/open";
import type { Component, Project } from "../../../shared/contract";
import { undo } from "../../../shared/state/session";

const HOSTILE = '<img src=x onerror="alert(1)">';
const everywhere = { on_board: true, in_bill: true, in_placement: true };

async function openComponent(id = ITEMS.r1, prepare?: (project: Project) => void) {
  const opened = await open(CIRCUIT, prepare);
  await click(opened.renderer, `unit:${id}:1`);
  return opened;
}

const componentOf = (id: string): Component | undefined => shownCircuit().components.find((one) => one.id === id);
const changed = (component: string, change: object) => ({ type: "change_component", component, ...change });
const inField = (label: string) => fields().find(([name]) => name === label)?.[1];

describe("T-CIRCUITUI-01: the fields of a component", () => {
  it.each([
    ["Reference", "R7", { reference: "R7" }, "Change reference"],
    ["Reference", "", { reference: "" }, "Change reference"],
    ["Value", "22k", { value: "22k" }, "Change value"],
    ["Value", "", { value: "" }, "Change value"],
    ["Footprint", "Resistor_SMD:R_0402_1005Metric", { footprint: "Resistor_SMD:R_0402_1005Metric" }, "Change footprint"],
  ])("%s becomes %j with one change, which undo takes back", async (label, typed, change, name) => {
    const { fake } = await openComponent();
    const before = inField(label);
    await enter(label, typed);
    expect(sentSteps(fake)).toEqual([[changed(ITEMS.r1, change)]]);
    expect(sentLabels(fake)).toEqual([name]);
    expect(inField(label)).toBe(typed);
    await act(undo);
    expect(inField(label)).toBe(before);
  });

  it.each([
    ["Fitted", { fitted: false }],
    ["On the board", { on_board: false }],
    ["In the bill of materials", { in_bill: false }],
    ["In the placement list", { in_placement: false }],
  ])("%s is changed by a click", async (label, change) => {
    const { fake } = await openComponent();
    tick(label);
    await settle();
    await settle();
    expect(sentSteps(fake)).toEqual([[changed(ITEMS.r1, change)]]);
    expect(inField(label)).toBe(false);
    await act(undo);
    expect(inField(label)).toBe(true);
  });

  it("says at the field why it was refused, and nothing changes", async () => {
    const { fake } = await openComponent();
    await enter("Reference", "R2");
    expect(noteAt("Reference")).toBe("R2 is taken already.");
    expect(reasons()).toEqual(["R2 is taken already."]);
    expect(componentOf(ITEMS.r1)?.reference).toBe("R1");
    expect(inField("Reference")).toBe("R2");
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "The app does not want it." });
    tick("Fitted");
    await settle();
    expect(reasons()).toEqual(["R2 is taken already.", "The app does not want it."]);
    expect(inField("Fitted")).toBe(true);
  });

  it("begins anew for another component", async () => {
    const { renderer } = await openComponent();
    await enter("Reference", "R2");
    await click(renderer, `unit:${ITEMS.r2}:1`);
    expect([inField("Reference"), reasons()]).toEqual(["R2", []]);
    await click(renderer, `unit:${ITEMS.r1}:1`);
    expect([inField("Reference"), reasons()]).toEqual(["R1", []]);
  });

  it("says over the page what was refused after something else was selected", async () => {
    const { fake, renderer } = await openComponent();
    const answer = holdBack(fake, "change_draft", () => {
      throw { code: "INVALID_ARGS", message: "The app does not want it.", details: null };
    });
    fill("Value", "22k");
    fireEvent.blur(screen.getByLabelText("Value"));
    await click(renderer, `unit:${ITEMS.r2}:1`);
    await answer();
    expect(reasons()).toEqual(["The app does not want it."]);
    expect(screen.getByRole("alert").closest(".fl-pane")).not.toBeNull();
  });
});

describe("T-CIRCUITUI-01: further fields of a component", () => {
  const withFields = (fields: Record<string, string>) => ({ circuits }: Project) => {
    Object.assign(circuits[0]?.components[2] ?? {}, { fields });
  };
  const add = async (name: string, value: string) => {
    fill("Name of a new field", name);
    fill("Value of a new field", value);
    await submit("Add field");
    await settle();
  };

  it("are added, changed and deleted, each with one change", async () => {
    const { fake } = await openComponent();
    await add(" MPN ", " RC0603 ");
    expect(inField("MPN")).toBe("RC0603");
    expect(screen.getByLabelText<HTMLInputElement>("Name of a new field").value).toBe("");
    await enter("MPN", "RC0402");
    await submit("Delete MPN");
    await settle();
    expect(inField("MPN")).toBeUndefined();
    expect(sentSteps(fake)).toEqual([
      [changed(ITEMS.r1, { fields: { MPN: "RC0603" } })],
      [changed(ITEMS.r1, { fields: { MPN: "RC0402" } })],
      [changed(ITEMS.r1, { fields: { MPN: null } })],
    ]);
    expect(sentLabels(fake)).toEqual(["Add field", "Change field", "Delete field"]);
  });

  it("T-PANEL-23: are deleted one at a time, also by a double click", async () => {
    const { fake } = await openComponent(ITEMS.r1, withFields({ Maker: "Yageo", MPN: "RC0603" }));
    await doubleClick(() => screen.getAllByRole("button", { name: /^Delete (Maker|MPN)$/ })[0]);
    expect(sentSteps(fake)).toEqual([[changed(ITEMS.r1, { fields: { Maker: null } })]]);
    expect(inField("MPN")).toBe("RC0603");
  });

  it.each([
    ["", "Enter a name for the field."],
    [" MPN", "There is a field with this name already."],
  ])("need a name of their own: %j is not sent", async (name, reason) => {
    const { fake } = await openComponent(ITEMS.r1, withFields({ MPN: "RC0603" }));
    await add(name, "1");
    expect(reasons()).toEqual([reason]);
    expect(sentSteps(fake)).toEqual([]);
  });

  it("keep what was typed when they are refused, and say why", async () => {
    const { fake } = await openComponent(ITEMS.r1, withFields({ MPN: "RC0603" }));
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "The app does not want it." });
    await add("Maker", "Yageo");
    expect(reasons()).toEqual(["The app does not want it."]);
    expect(screen.getByLabelText<HTMLInputElement>("Name of a new field").value).toBe("Maker");
    await submit("Delete MPN");
    expect(reasons()).toHaveLength(2);
    expect(inField("MPN")).toBe("RC0603");
  });

  it("stand in the order in which people count, with names and values as they are", async () => {
    const { view } = await openComponent(ITEMS.r1, withFields({ "Part 10": "b", "Part 9": "a", [HOSTILE]: HOSTILE }));
    const names = fields().map(([name]) => name);
    expect(names.slice(-3)).toEqual([HOSTILE, "Part 9", "Part 10"]);
    expect(inField(HOSTILE)).toBe(HOSTILE);
    expect(view.container.querySelector("img")).toBeNull();
  });
});

describe("T-CIRCUITUI-01: the footprint of a component", () => {
  const details = { reference: "R1", value: "10k", footprint: ITEMS.resistorFootprint, fitted: true, presence: everywhere, fields: {} };
  const exactly = (footprint: string | null) => [{ type: "set_details", component: ITEMS.r1, details: { ...details, footprint } }];

  it.each([
    ["taken from the project when that has it", "Library:MountingHole", ITEMS.holeFootprint, "Change footprint"],
    ["taken away when nothing is left of its name", "", null, "Remove footprint"],
  ])("is %s", async (_, typed, footprint, label) => {
    const { fake } = await openComponent();
    await enter("Footprint", typed);
    expect(sentEdits(fake)).toEqual([exactly(footprint)]);
    expect(fake.applied[0]?.label).toBe(label);
    expect(sentSteps(fake)).toEqual([]);
    expect([inField("Footprint"), componentOf(ITEMS.r1)?.footprint]).toEqual([typed, footprint]);
  });

  it.each([
    ["R_0402", "Enter the library as well, such as Resistor_SMD:R_0603_1608Metric."],
    ["Resistor_SMD:", "Enter the library as well, such as Resistor_SMD:R_0603_1608Metric."],
    ["Resistor_SMD:R_9999", "The library has no Resistor_SMD:R_9999."],
  ])("cannot be %j, and says why", async (typed, reason) => {
    await openComponent();
    await enter("Footprint", typed);
    expect(noteAt("Footprint")).toBe(reason);
    expect(componentOf(ITEMS.r1)?.footprint).toBe(ITEMS.resistorFootprint);
  });

  it("offers those that the project has already", async () => {
    await openComponent();
    const field = screen.getByLabelText<HTMLInputElement>("Footprint");
    expect([...(field.list?.options ?? [])].map(({ value }) => value)).toEqual(["Library:MountingHole", "Library:R_0603"]);
  });

  it("comes from the library with footprints, unless that is closed without a choice", async () => {
    const { fake } = await openComponent();
    await submit("Choose…");
    await settle();
    expect(screen.getByRole("dialog", { name: "Footprints" })).toBeDefined();
    press("Cancel");
    await settle();
    expect([isLibraryOpen(), sentSteps(fake)]).toEqual([false, []]);
    await submit("Choose…");
    await settle();
    await takeFromLibrary(1);
    const name = "Resistor_SMD:R_0603_1608Metric";
    expect(sentSteps(fake)).toEqual([[changed(ITEMS.r1, { footprint: name })]]);
    expect(inField("Footprint")).toBe(name);
  });
});

describe("the pins of a component", () => {
  const withPins = (count: number) => (project: Project) => {
    const pins = Array.from({ length: count }, (_, index) => pin(String(count - index), `P${count - index}`, 10 * index));
    project.symbols[0] = symbol(ITEMS.resistorSymbol, "Big", pins);
  };

  it("are listed with their nets, and follow a change by an agent", async () => {
    const { fake } = await openComponent();
    expect(rows("Pins")).toEqual([["1", "", "LED"], ["2", "", "Left open"]]);
    await draftAs(fake, "agent", [{ type: "connect", net: "LAMP", pins: ["R1.2"] }]);
    expect(rows("Pins")).toEqual([["1", "", "LED"], ["2", "", "LAMP"]]);
  });

  it("are listed in the order in which people count, a hundred at first", async () => {
    await openComponent(ITEMS.r2, withPins(120));
    expect(rows("Pins")).toHaveLength(100);
    expect([rows("Pins")[1], rows("Pins")[99]]).toEqual([["2", "P2", "None"], ["100", "P100", "None"]]);
    await submit("Show all 120 pins");
    await settle();
    expect(rows("Pins")).toHaveLength(120);
    expect(screen.queryByRole("button", { name: /^Show all/ })).toBeNull();
  });

  it("are listed without nets when those cannot be read, and it says so", async () => {
    const { fake, renderer } = await open(CIRCUIT);
    fake.refuse("query_nets", { code: "INTERNAL", message: "The app is confused." });
    await click(renderer, `unit:${ITEMS.r1}:1`);
    expect(reasons()).toEqual(["The nets could not be read. The app is confused."]);
    expect(rows("Pins")).toEqual([["1", "", ""], ["2", "", "Left open"]]);
  });
});

describe("T-CIRCUITUI-01: units that stand on no page", () => {
  const inParts = (count: number) => (project: Project) => {
    const units = Array.from({ length: count }, (_, index) => ({ name: "", pins: [pin(String(index + 1), "", 0)], drawings: [], texts: [] }));
    project.symbols[0] = symbol(ITEMS.resistorSymbol, "Gates", [], { units });
  };

  it("are placed from the details, one after the other", async () => {
    const { fake, renderer } = await openComponent(ITEMS.r1, inParts(3));
    expect(screen.getByText("Units B, C stand on no page.")).toBeDefined();
    const mouse = mouseOver(renderer);
    await submit("Place them");
    await settle();
    await mouse.click([20.32, 10.16]);
    await mouse.click([40.64, 10.16]);
    const place = { type: "place", component: ITEMS.r1, page: ITEMS.mainPage, turn: 0, mirrored: false };
    expect(sentSteps(fake).slice(0, 2)).toEqual([
      [{ ...place, unit: 2, at: [20.32, 10.16] }],
      [{ ...place, unit: 3, at: [40.64, 10.16] }],
    ]);
    expect(componentOf(ITEMS.r1)?.units.map(({ unit }) => unit)).toEqual([1, 2, 3]);
  });

  it("are named, and are nothing to speak of when all stand somewhere", async () => {
    const { renderer } = await openComponent(ITEMS.r1, inParts(2));
    expect(screen.getByText("Unit B stands on no page.")).toBeDefined();
    expect(screen.getByRole("button", { name: "Place it" })).toBeDefined();
    await click(renderer, undefined);
    expect(fields()).toEqual([]);
    expect(screen.queryByText(/on no page/)).toBeNull();
  });
});

describe("T-CIRCUITUI-01: several components at once", () => {
  async function openBoth(prepare?: (project: Project) => void) {
    const opened = await open(CIRCUIT, prepare);
    await click(opened.renderer, `unit:${ITEMS.r1}:1`);
    await click(opened.renderer, `unit:${ITEMS.r2}:1`, { ctrlKey: true });
    return opened;
  }

  it("get the same value and footprint, each with one change", async () => {
    const { fake } = await openBoth();
    expect(screen.getByRole("heading", { name: "Both components" })).toBeDefined();
    expect(fields()).toEqual([["Value", ""], ["Footprint", ""]]);
    expect(screen.getByLabelText<HTMLInputElement>("Value").placeholder).toBe("Different ones");
    await enter("Value", "22k");
    await enter("Footprint", "Resistor_SMD:R_0402_1005Metric");
    const both = [ITEMS.r2, ITEMS.r1];
    expect(sentSteps(fake)).toEqual([
      both.map((id) => changed(id, { value: "22k" })),
      both.map((id) => changed(id, { footprint: "Resistor_SMD:R_0402_1005Metric" })),
    ]);
    expect(fields()).toEqual([["Value", "22k"], ["Footprint", "Resistor_SMD:R_0402_1005Metric"]]);
    await act(undo);
    expect(both.map((id) => componentOf(id)?.footprint)).toEqual([null, ITEMS.resistorFootprint]);
  });

  it("keep everything else when the project has the footprint already", async () => {
    const { fake } = await openBoth();
    await enter("Footprint", "Library:R_0603");
    const rest = { presence: everywhere, fields: {}, footprint: ITEMS.resistorFootprint };
    expect(sentEdits(fake)).toEqual([
      [
        { type: "set_details", component: ITEMS.r2, details: { reference: "R2", value: "330", fitted: false, ...rest } },
        { type: "set_details", component: ITEMS.r1, details: { reference: "R1", value: "10k", fitted: true, ...rest } },
      ],
    ]);
  });

  it("have nothing in common to change when only one of them is a component", async () => {
    const { renderer } = await open(CIRCUIT);
    await click(renderer, `unit:${ITEMS.r1}:1`);
    await click(renderer, `wire:${ITEMS.wire}`, { ctrlKey: true });
    expect(fields()).toEqual([]);
    await click(renderer, `pin:${ITEMS.r2}:1`, { ctrlKey: true });
    expect(fields()).toEqual([]);
  });
});
