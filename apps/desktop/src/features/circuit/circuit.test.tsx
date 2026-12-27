import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT, captionsOf, circuit, component, ITEMS, onPage, page, pin, symbol } from "../../../test/support/electronics";
import { click, facts, fields, listed, marked, open, picture } from "../../../test/support/flat";
import { fill, press, submit } from "../../../test/support/form";
import { changeAs, settle } from "../../../test/support/open";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id } from "../../dev/sample";
import type { CircuitSymbol, Command, Page, Project } from "../../shared/contract";
import { undo } from "../../shared/state/session";
import { itemSelection } from "../../shared/state/itemSelection";
import { openDocument } from "../../shared/state/workspace";

const HOSTILE = '<img src=x onerror="alert(1)"><b>Bold</b>';
const EXTRA = id(503);

const addPage = (added: Page): Command => ({
  type: "edit_circuit",
  circuit: ITEMS.circuit,
  edits: [{ type: "add_page", page: added }],
});

const addR3 = (page: string): Command => ({
  type: "edit_circuit",
  circuit: ITEMS.circuit,
  edits: [{ type: "add_component", component: component(id(514), "R3", { units: [onPage(page, 10, 10)] }) }],
});

const setNet = (net: string): Command => ({
  type: "edit_circuit",
  circuit: ITEMS.circuit,
  edits: [{ type: "set_pins", component: ITEMS.r1, pins: { "1": { type: "net", net, length: 2.54 } } }],
});

const tabs = () => within(screen.getByRole("navigation", { name: "Pages" })).getAllByRole("button");
const openTab = () => tabs().find((tab) => tab.getAttribute("aria-current") === "page")?.textContent;
const pagesAskedFor = (fake: FakeBackend) =>
  fake.calls.flatMap(({ args }) => (args.request ? (args.request as { page: string }).page : []));
const title = () => screen.getByRole("heading", { level: 3 }).textContent;

const withPins = (...pins: CircuitSymbol["units"][number]["pins"]) => (project: Project) => {
  project.symbols[0] = symbol(ITEMS.resistorSymbol, "Big", pins);
};

describe("the pages of a circuit", () => {
  it("shows the first one, and another at a click on its tab", async () => {
    const { fake } = await open(CIRCUIT);
    expect(tabs().map(({ textContent }) => textContent)).toEqual(["Main", "Power"]);
    expect(openTab()).toBe("Main");
    expect(screen.getByRole("application", { name: "Page Main" })).toBeDefined();
    await submit("Power");
    expect(openTab()).toBe("Power");
    expect(screen.getByRole("application", { name: "Page Power" })).toBeDefined();
    expect(pagesAskedFor(fake)).toEqual([ITEMS.mainPage, ITEMS.powerPage]);
  });

  it("keeps the chosen page when others change, and shows the first when it disappears", async () => {
    const { fake } = await open(CIRCUIT);
    await submit("Power");
    await changeAs(fake, "agent", [addPage(page(EXTRA, "Extra"))]);
    expect(openTab()).toBe("Power");
    await submit("Extra");
    expect(openTab()).toBe("Extra");
    await act(undo);
    expect(tabs().map(({ textContent }) => textContent)).toEqual(["Main", "Power"]);
    expect(openTab()).toBe("Main");
  });

  it("still knows the chosen page after a look at the board", async () => {
    await open(CIRCUIT);
    await submit("Power");
    act(() => openDocument(BOARD));
    act(() => openDocument(CIRCUIT));
    await settle();
    expect(openTab()).toBe("Power");
  });

  it("says when there is nothing on a page, until there is", async () => {
    const { fake } = await open(CIRCUIT, ({ circuits }) => circuits[0]?.pages.unshift(page(EXTRA, "Extra")));
    expect(picture().textContent).toBe("There is nothing on this page yet.");
    await changeAs(fake, "agent", [addR3(EXTRA)]);
    expect(picture().textContent).toBe("");
  });

  it("says when a circuit has no pages", async () => {
    await open(CIRCUIT, ({ circuits }) => (circuits[0] = circuit(ITEMS.circuit, "Empty")));
    expect(screen.getByText("This circuit has no pages yet.")).toBeDefined();
    expect(screen.getByText("There are no components yet.")).toBeDefined();
  });
});

describe("the details of what is selected on a page", () => {
  const everywhere = [["Fitted", true], ["On the board", true], ["In the bill of materials", true], ["In the placement list", true]];
  const SHOWN = [["Show reference", true], ["Show value", true]];
  const SIMULATED = ["Simulation", "From its value"];

  it.each<[string, string, unknown[][], string[][]]>([
    [
      `unit:${ITEMS.r1}:1`,
      "Component",
      [["Reference", "R1"], ["Value", "10k"], ["Footprint", "Library:R_0603"], SIMULATED, ...everywhere, ...SHOWN],
      [["Symbol", "Resistor"]],
    ],
    [
      `unit:${ITEMS.r2}:1`,
      "Component",
      [
        ["Reference", "R2"],
        ["Value", "330"],
        ["Footprint", ""],
        SIMULATED,
        ["Fitted", false],
        ...everywhere.slice(1),
        ...SHOWN,
      ],
      [["Symbol", "Resistor"]],
    ],
    [
      `pin:${ITEMS.r1}:1`,
      "Pin",
      [["Net name", "LED"], ["Left open on purpose", false]],
      [["Net", "LED"], ["Number", "1"], ["Name", "None"], ["Component", "R1"]],
    ],
    [
      `pin:${ITEMS.r1}:2`,
      "Pin",
      [["Net name", ""], ["Left open on purpose", true]],
      [["Net", "None"], ["Number", "2"], ["Name", "None"], ["Component", "R1"]],
    ],
    [`supply:${ITEMS.supply}`, "Supply", [["Name", "GND"]], [["Symbol", "GND"], ["Page", "Main"]]],
    [`wire:${ITEMS.wire}`, "Wire", [], [["Net", "LED"], ["Length", "12.7\u00a0mm"], ["Page", "Main"]]],
    [`label:${ITEMS.label}`, "Net name", [["Name", "LED"]], [["Page", "Main"]]],
    [`text:${ITEMS.note}`, "Text", [["Text", "Blinks once a second"], ["Size", "1.27"]], [["Page", "Main"]]],
  ])("T-CIRCUITUI-01: has a field for everything that can be corrected about %s", async (item, kind, inFields, asFacts) => {
    const { renderer } = await open(CIRCUIT);
    await click(renderer, item);
    expect(title()).toBe(kind);
    expect(fields()).toEqual(inFields);
    expect(facts()).toEqual(asFacts);
  });

  it.each<[string, string, string[][]]>([
    [
      `unit:${ITEMS.r1}:1`,
      "Component",
      [["Reference", "R1"], ["Value", "10k"], ["Symbol", "Resistor"], ["Footprint", "R_0603"]],
    ],
    [
      `unit:${ITEMS.r2}:1`,
      "Component",
      [
        ["Reference", "R2"],
        ["Value", "330"],
        ["Symbol", "Resistor"],
        ["Footprint", "None chosen"],
        ["Status", "Not fitted"],
      ],
    ],
    [`pin:${ITEMS.r1}:1`, "Pin", [["Number", "1"], ["Name", "None"], ["Net", "LED"], ["Component", "R1"]]],
    [
      `pin:${ITEMS.r1}:2`,
      "Pin",
      [["Number", "2"], ["Name", "None"], ["Component", "R1"], ["Status", "Not connected on purpose"]],
    ],
    [`supply:${ITEMS.supply}`, "Supply", [["Name", "GND"], ["Symbol", "GND"], ["Page", "Main"]]],
    [`wire:${ITEMS.wire}`, "Wire", [["Length", "12.7\u00a0mm"], ["Page", "Main"]]],
    [`label:${ITEMS.label}`, "Net name", [["Name", "LED"], ["Page", "Main"]]],
    [`text:${ITEMS.note}`, "Text", [["Text", "Blinks once a second"], ["Page", "Main"]]],
  ])("tells about %s among several", async (item, kind, expected) => {
    const { renderer } = await open(CIRCUIT);
    const other = item.startsWith("text") ? `wire:${ITEMS.wire}` : `text:${ITEMS.note}`;
    await click(renderer, item);
    await click(renderer, other, { ctrlKey: true });
    expect(screen.getAllByRole("heading", { level: 3 })[0]?.textContent).toBe(kind);
    expect(facts().slice(0, -2)).toEqual(expected);
    expect(fields()).toEqual([]);
  });

  it("finds a pin whose number contains colons", async () => {
    const { renderer } = await open(CIRCUIT, withPins(pin("A:1:2", "VCC", 2)));
    await click(renderer, `pin:${ITEMS.r1}:A:1:2`);
    expect(facts()).toEqual([["Net", "None"], ["Number", "A:1:2"], ["Name", "VCC"], ["Component", "R1"]]);
  });

  it("measures in the units of the project", async () => {
    const { renderer } = await open(CIRCUIT, (project) => (project.units = "inches"));
    await click(renderer, `wire:${ITEMS.wire}`);
    expect(facts()).toContainEqual(["Length", "0.5\u00a0in"]);
  });

  it("says what is missing in the project", async () => {
    const { renderer } = await open(CIRCUIT, ({ circuits }) => {
      Object.assign(circuits[0]?.components[2] ?? {}, { symbol: ITEMS.missing, footprint: ITEMS.missing, value: "" });
    });
    await click(renderer, `unit:${ITEMS.r1}:1`);
    expect(facts()).toEqual([["Symbol", "Missing in this project"]]);
    expect(fields().slice(0, 3)).toEqual([["Reference", "R1"], ["Value", ""], ["Footprint", ""]]);
    expect(screen.getByLabelText("Footprint").closest(".ui-field")?.textContent).toContain("Missing in this project.");
    await click(renderer, `text:${ITEMS.note}`, { ctrlKey: true });
    expect(facts().slice(0, -2)).toEqual([
      ["Reference", "R1"],
      ["Value", "None"],
      ["Symbol", "Missing in this project"],
      ["Footprint", "Missing in this project"],
    ]);
  });

  it("shows words from the project as words", async () => {
    const { renderer, view } = await open(CIRCUIT, ({ circuits }) => {
      Object.assign(circuits[0]?.pages[0]?.texts[0] ?? {}, { text: HOSTILE });
      Object.assign(circuits[0]?.pages[1] ?? {}, { name: HOSTILE });
    });
    await click(renderer, `text:${ITEMS.note}`);
    expect(fields()[0]).toEqual(["Text", HOSTILE]);
    expect(tabs()[1]?.textContent).toBe(HOSTILE);
    expect(view.container.querySelector("img, b")).toBeNull();
  });

  it("tells about all of several, and how to get there when nothing is selected", async () => {
    const { renderer } = await open(CIRCUIT);
    await click(renderer, `label:${ITEMS.label}`);
    await click(renderer, `wire:${ITEMS.wire}`, { ctrlKey: true });
    expect(screen.getByRole("region", { name: "Selection (2)" })).toBeDefined();
    expect(screen.getAllByRole("heading", { level: 3 }).map(({ textContent }) => textContent)).toEqual(["Net name", "Wire"]);
    press("Clear the selection");
    expect(screen.getByText(/^Select something in the picture/)).toBeDefined();
  });

  it("follows changes to what is selected, and lets go of what is gone", async () => {
    const { fake, renderer } = await open(CIRCUIT, withPins(pin("1", "", 2)));
    await changeAs(fake, "agent", [addR3(ITEMS.mainPage)]);
    await click(renderer, `unit:${id(514)}:1`);
    await click(renderer, `pin:${ITEMS.r1}:1`, { ctrlKey: true });
    await act(undo);
    expect(itemSelection.get().selected).toEqual([`pin:${ITEMS.r1}:1`]);
    await changeAs(fake, "agent", [setNet("LAMP")]);
    expect(facts()).toContainEqual(["Net", "LAMP"]);
  });

  it("ends when another page is opened", async () => {
    const { renderer } = await open(CIRCUIT);
    await click(renderer, `wire:${ITEMS.wire}`);
    await submit("Power");
    expect(itemSelection.get().selected).toEqual([]);
    expect(renderer.last("setHighlight")).toEqual([undefined, []]);
  });
});

describe("the list of components", () => {
  const many = (count: number) => ({ circuits }: Project) => {
    const components = Array.from({ length: count }, (_, index) =>
      component(id(1000 + index), `R${count - index}`, { units: [onPage(ITEMS.mainPage, index, 0)] }),
    );
    Object.assign(circuits[0] ?? {}, { components });
  };

  it("is sorted as people count", async () => {
    await open(CIRCUIT);
    expect(screen.getByRole("region", { name: "Components (3)" })).toBeDefined();
    expect(listed()).toEqual(["R1 10k", "R2 330", "R10 1k"]);
  });

  it("is filtered by reference or value, written large or small", async () => {
    await open(CIRCUIT);
    fill("Filter the components", " r1");
    expect(listed()).toEqual(["R1 10k", "R10 1k"]);
    fill("Filter the components", "K");
    expect(listed()).toEqual(["R1 10k", "R10 1k"]);
    fill("Filter the components", "33");
    expect(listed()).toEqual(["R2 330"]);
    fill("Filter the components", "C1");
    expect(screen.getByText("No component matches this.")).toBeDefined();
  });

  it("shows the first 200 of many, and says how many more there are", async () => {
    await open(CIRCUIT, many(5000));
    expect(listed()).toHaveLength(200);
    expect([listed()[0], listed()[199]]).toEqual(["R1 10k", "R200 10k"]);
    expect(screen.getByText("4800 more. Type above to find them.")).toBeDefined();
    fill("Filter the components", "R499");
    expect(listed()).toEqual(["R499 10k", ...Array.from({ length: 10 }, (_, digit) => `R499${digit} 10k`)]);
    expect(screen.queryByText(/ more\./)).toBeNull();
  });

  it("selects a component at a click, brings it into view, and keeps the filter for the next one", async () => {
    const { renderer } = await open(CIRCUIT);
    fill("Filter the components", "R1");
    await submit("R1 10k");
    expect(renderer.last("show")).toEqual([100, 100, 20, false]);
    expect(renderer.last("setHighlight")?.[1]).toEqual([`unit:${ITEMS.r1}:1`, ...captionsOf(`${ITEMS.r1}:1`)]);
    expect(fields()[0]).toEqual(["Reference", "R1"]);
    press("Clear the selection");
    expect(listed()).toEqual(["R1 10k", "R10 1k"]);
  });

  it("T-PANEL-13 stays while something is selected, and marks the components of it", async () => {
    const { renderer } = await open(CIRCUIT);
    expect(marked()).toEqual([]);
    await click(renderer, `unit:${ITEMS.r1}:1`);
    expect(listed()).toEqual(["R1 10k", "R2 330", "R10 1k"]);
    expect(marked()).toEqual(["R1 10k"]);
    await click(renderer, `wire:${ITEMS.wire}`, { ctrlKey: true });
    expect(marked()).toEqual(["R1 10k"]);
    await click(renderer, `pin:${ITEMS.r1}:1`);
    expect(marked()).toEqual([]);
  });

  it("T-PANEL-13 marks a component that is chosen in it, also with a filter", async () => {
    await open(CIRCUIT);
    fill("Filter the components", "R1");
    await submit("R1 10k");
    expect([listed(), marked()]).toEqual([["R1 10k", "R10 1k"], ["R1 10k"]]);
    expect(fields()[0]).toEqual(["Reference", "R1"]);
  });

  it("shows all of a large symbol", async () => {
    const { renderer } = await open(CIRCUIT, withPins(pin("1", "", 63.5), pin("2", "", -40)));
    await submit("R1 10k");
    expect(renderer.last("show")).toEqual([100, 100, 63.5, false]);
  });

  it("opens the page on which the component stands", async () => {
    const { renderer } = await open(CIRCUIT);
    await submit("R10 1k");
    expect(openTab()).toBe("Power");
    expect(itemSelection.get().selected).toEqual([`unit:${ITEMS.r10}:1`]);
    const steps = renderer.names().filter((name) => ["clear", "show", "update"].includes(name));
    expect(steps).toEqual(["clear", "update", "clear", "show", "update"]);
    expect(renderer.last("show")).toEqual([50, 60, 20, false]);
    expect(renderer.last("setHighlight")?.[1]).toEqual([`unit:${ITEMS.r10}:1`, ...captionsOf(`${ITEMS.r10}:1`)]);
  });

  it("stays on the open page when a unit of the component stands there", async () => {
    const { renderer } = await open(CIRCUIT, ({ circuits }) => {
      const units = [onPage(ITEMS.powerPage, 5, 5, 1), onPage(ITEMS.mainPage, 70, 80, 2)];
      Object.assign(circuits[0]?.components[0] ?? {}, { units });
    });
    await submit("R10 1k");
    expect(openTab()).toBe("Main");
    expect(renderer.last("show")).toEqual([70, 80, 20, false]);
    expect(itemSelection.get().selected).toEqual([`unit:${ITEMS.r10}:2`]);
  });

  it("cannot show a component that stands on no page, and says why", async () => {
    await open(CIRCUIT, ({ circuits }) => circuits[0]?.components.push(component(id(514), "R3")));
    const row = screen.getByRole<HTMLButtonElement>("button", { name: "R3 10k" });
    expect(row.disabled).toBe(true);
    expect(row.title).toBe("It does not stand on any page.");
    fireEvent.click(row);
    expect(itemSelection.get().selected).toEqual([]);
  });
});
