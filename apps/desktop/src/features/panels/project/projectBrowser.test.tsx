import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { electronics, ITEMS } from "../../../../test/support/electronics";
import { doubleClick, press, submit, turnTo } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { id, IDS } from "../../../dev/sample";
import type { Command, Project, SimulationModel } from "../../../shared/contract";
import { openDocument, workspace } from "../../../shared/state/workspace";
import { ModeTabs } from "./ModeTabs";
import { ProjectBrowser } from "./ProjectBrowser";

type Title = Parameters<typeof turnTo>[0];

async function open(prepare: (project: Project) => void = (project) => Object.assign(project, electronics())) {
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

/** The mode that shows this list, with symbols and footprints unfolded. */
async function openList(title: string): Promise<FakeBackend> {
  const fake = await open();
  if (title === "Symbols") {
    await turnTo("Circuits");
    press("Show symbols");
  } else if (title === "Footprints") {
    await turnTo("Boards");
    press("Show footprints");
  } else await turnTo(title as Title);
  return fake;
}

const ledModel = (number: number, name: string): SimulationModel => ({
  id: id(number),
  name,
  behavior: { origin: "data_sheet", kind: "led", forward_voltage: 2.1, forward_current: 0.02 },
});
const GREEN = ledModel(820, "Green LED");
const SPARE = ledModel(821, "Spare LED");

/** Two components have the first model, and nothing has the second. */
function withModels(project: Project): void {
  Object.assign(project, electronics(), { simulation_models: [GREEN, SPARE] });
  for (const component of project.circuits[0]?.components ?? []) {
    if (["R2", "R10"].includes(component.reference)) {
      component.simulation = { type: "model", model: GREEN.id, copies: [{ A: "1", K: "2" }] };
    }
  }
}

const headings = () => screen.getAllByRole("heading", { level: 2 }).map(({ textContent }) => textContent);
const group = (title: string) => screen.getByRole("region", { name: title });
const rows = (title: string) => [...group(title).querySelectorAll(".pn-row")].map(({ textContent }) => textContent);
const unused = (title: string) =>
  within(group(title))
    .queryAllByText("unused")
    .map((mark) => mark.closest("li")?.querySelector(".pn-row")?.textContent);
const rowOf = (title: string, name: string) => within(group(title)).getByRole("button", { name });

describe("T-PANEL-05 the kinds of things in a project", () => {
  it.each<[Title, Record<string, string[]>]>([
    ["Parts", { Parts: ["Bracket plate", "Pin block"], Numbers: [] }],
    ["Assemblies", { Assemblies: ["Bracket with pin"] }],
    ["Drawings", { Drawings: ["Bracket plate"] }],
    ["Circuits", { Circuits: ["Blinker"], Symbols: [] }],
    ["Boards", { Boards: ["Blinker board"], Footprints: [] }],
  ])("T-PANEL-05 lists under %s only what belongs there", async (mode, lists) => {
    await open();
    await turnTo(mode);
    expect(headings()).toEqual(["Project Bracket", ...Object.keys(lists)]);
    expect(Object.fromEntries(Object.keys(lists).map((title) => [title, rows(title)]))).toEqual(lists);
  });

  it.each<[Title, string, string[]]>([
    ["Circuits", "Symbols", ["Resistor", "GND"]],
    ["Boards", "Footprints", ["R_0603", "MountingHole"]],
  ])("T-PANEL-05 lists in %s the %s once they are asked for, until they are put away", async (mode, title, names) => {
    await open();
    await turnTo(mode);
    const button = () => screen.getByRole("button", { name: new RegExp(`^(Show|Hide) ${title.toLowerCase()}$`) });
    expect([button().getAttribute("aria-expanded"), rows(title)]).toEqual(["false", []]);
    fireEvent.click(button());
    expect([button().getAttribute("aria-expanded"), rows(title)]).toEqual(["true", names]);
    fireEvent.click(button());
    expect(rows(title)).toEqual([]);
  });

  it("T-PANEL-05 marks the symbols and footprints that nothing uses", async () => {
    const fake = await openList("Symbols");
    const [symbol] = fake.project.symbols;
    if (symbol) await changeAs(fake, "agent", [{ type: "add_symbol", symbol: { ...symbol, id: id(800), name: "Spare" } }]);
    expect(unused("Symbols")).toEqual(["Spare"]);
    await turnTo("Boards");
    press("Show footprints");
    expect(unused("Footprints")).toEqual([]);
    await changeAs(fake, "agent", [{ type: "delete_circuit", circuit: ITEMS.circuit }]);
    await turnTo("Circuits");
    expect(unused("Symbols")).toEqual(["Resistor", "GND", "Spare"]);
    await turnTo("Boards");
    expect(unused("Footprints")).toEqual(["R_0603", "MountingHole"]);
  });

  it.each<Title>(["Circuits", "Boards"])("T-PANEL-05 has no second heading in %s as long as there is nothing for it", async (mode) => {
    await open(() => undefined);
    await turnTo(mode);
    expect(headings()).toEqual(["Project Bracket", mode]);
  });

  it.each([
    ["Circuits", "Blinker", { type: "circuit", id: ITEMS.circuit }],
    ["Boards", "Blinker board", { type: "board", id: ITEMS.board }],
    ["Drawings", "Bracket plate", { type: "drawing", id: IDS.drawing }],
    ["Symbols", "Resistor", { type: "symbol", id: ITEMS.resistorSymbol }],
    ["Footprints", "R_0603", { type: "footprint", id: ITEMS.resistorFootprint }],
  ])("T-PANEL-05 opens from %s what is clicked, and marks it", async (title, name, document) => {
    await openList(title);
    fireEvent.click(rowOf(title, name));
    expect(workspace.get().document).toEqual(document);
    expect(rowOf(title, name).getAttribute("aria-current")).toBe("true");
  });

  it.each<[Title, string[]]>([
    ["Parts", ["New part", "New number"]],
    ["Assemblies", ["New assembly"]],
    ["Drawings", ["New drawing"]],
    ["Circuits", ["New circuit"]],
    ["Boards", ["New board: every circuit has one"]],
  ])("T-PANEL-05 offers in %s to add one more, and nothing else", async (mode, labels) => {
    await open();
    await turnTo(mode);
    const added = screen.getAllByRole("button", { name: /^New / }).map((button) => button.getAttribute("aria-label"));
    expect(added).toEqual(labels);
  });

  it("T-PANEL-05 adds a circuit with one page in A4, and opens it", async () => {
    const fake = await openList("Circuits");
    await submit("New circuit");
    await settle();
    const id = expect.any(String) as string;
    const nothing = { wires: [], labels: [], supplies: [], texts: [] };
    const circuit = {
      id,
      name: "Circuit 1",
      pages: [{ id, name: "Page 1", size: [297, 210], ...nothing }],
      components: [],
      accepted: [],
      test_setups: [],
    };
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[{ type: "add_circuit", circuit }]]);
    expect(rows("Circuits")).toEqual(["Blinker", "Circuit 1"]);
    expect(workspace.get().document).toEqual({ type: "circuit", id: fake.project.circuits[1]?.id });
  });

  it.each<[string, string, Command]>([
    ["Circuits", "Blinker", { type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" }],
    ["Boards", "Blinker board", { type: "rename_board", board: ITEMS.board, name: "Lamp" }],
  ])("T-PANEL-05 renames one of the %s", async (title, name, command) => {
    const fake = await openList(title);
    press(`Rename ${name}`);
    const field = screen.getByRole("textbox", { name: `New name for ${name}` });
    fireEvent.change(field, { target: { value: "Lamp" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[command]]);
    expect(rows(title)).toEqual(["Lamp"]);
  });

  it("T-PANEL-05 has no way to rename a symbol or footprint", async () => {
    const fake = await openList("Symbols");
    expect(screen.queryByRole("button", { name: "Rename Resistor" })).toBeNull();
    fireEvent.keyDown(rowOf("Symbols", "Resistor"), { key: "F2" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(fake.applied).toEqual([]);
  });

  it.each<[string, string, Command]>([
    ["Circuits", "Blinker", { type: "delete_circuit", circuit: ITEMS.circuit }],
    ["Boards", "Blinker board", { type: "delete_board", board: ITEMS.board }],
    ["Symbols", "GND", { type: "delete_symbol", symbol: ITEMS.groundSymbol }],
    ["Footprints", "MountingHole", { type: "delete_footprint", footprint: ITEMS.holeFootprint }],
  ])("T-PANEL-05 deletes one of the %s with the key", async (title, name, command) => {
    const fake = await openList(title);
    fireEvent.keyDown(rowOf(title, name), { key: "Delete" });
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[command]]);
    expect(screen.queryByRole("button", { name })).toBeNull();
  });

  it.each([
    ["Parts", "Pin block"],
    ["Symbols", "GND"],
    ["Footprints", "MountingHole"],
  ])("T-PANEL-23 deletes one of the %s at a double click, although %s has moved up by then", async (title, next) => {
    const fake = await openList(title);
    await doubleClick(() => within(group(title)).getAllByRole("button", { name: /^Delete / })[0]);
    expect(rows(title)).toEqual([next]);
    expect(fake.applied).toHaveLength(1);
  });

  it("T-PANEL-05 leaves the project and says why when something is still used", async () => {
    const fake = await openList("Symbols");
    fake.refuse("change_apply", { code: "IN_USE", message: "the symbol is still used by R1, R2 and 1 more" });
    await submit("Delete Resistor");
    expect(screen.getByRole("alert").textContent).toBe("The symbol is still used by R1, R2 and 1 more.");
    expect(rows("Symbols")).toEqual(["Resistor", "GND"]);
  });

  it("T-PANEL-05 opens something else when the open circuit is deleted, which takes its board along", async () => {
    await open();
    act(() => openDocument({ type: "circuit", id: ITEMS.circuit }));
    await submit("Delete Blinker");
    expect(workspace.get().document).toEqual({ type: "part", id: IDS.bracket });
    await turnTo("Boards");
    expect(rows("Boards")).toEqual([]);
  });
});

describe("T-PANEL-20 the simulation models of a project", () => {
  const MODELS = "Simulation models";
  const lines = () => [...group(MODELS).querySelectorAll(".pn-item")].map(({ textContent }) => textContent);

  async function openModels(): Promise<FakeBackend> {
    const fake = await open(withModels);
    await turnTo("Circuits");
    press("Show simulation models");
    return fake;
  }

  it("T-PANEL-20 stand beside the symbols under the circuits, folded at first, and say who uses them", async () => {
    await open(withModels);
    expect(headings()).not.toContain(MODELS);
    await turnTo("Circuits");
    expect([headings().slice(1), rows(MODELS)]).toEqual([["Circuits", "Symbols", MODELS], []]);
    press("Show simulation models");
    expect(lines()).toEqual(["Green LEDUsed by R2 and R10", "Spare LEDunused"]);
    press("Hide simulation models");
    expect(rows(MODELS)).toEqual([]);
  });

  it("T-PANEL-20 have no heading as long as there are none", async () => {
    await open();
    await turnTo("Circuits");
    expect(headings().slice(1)).toEqual(["Circuits", "Symbols"]);
  });

  it("T-PANEL-20 can be renamed", async () => {
    const fake = await openModels();
    press("Rename Green LED");
    const field = screen.getByRole("textbox", { name: "New name for Green LED" });
    fireEvent.change(field, { target: { value: "LTST-C150" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    const command = { type: "rename_simulation_model", simulation_model: GREEN.id, name: "LTST-C150" };
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[command]]);
    expect(rows(MODELS)).toEqual(["LTST-C150", "Spare LED"]);
  });

  it("T-PANEL-20 can be deleted when nothing uses them", async () => {
    const fake = await openModels();
    fireEvent.keyDown(rowOf(MODELS, "Spare LED"), { key: "Delete" });
    await settle();
    const command = { type: "delete_simulation_model", simulation_model: SPARE.id };
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[command]]);
    expect(rows(MODELS)).toEqual(["Green LED"]);
  });

  it("T-PANEL-20 stay when they are in use, and it is said by which components", async () => {
    const fake = await openModels();
    fake.refuse("change_apply", { code: "IN_USE", message: "the simulation model is still used by R2 and R10" });
    await submit("Delete Green LED");
    expect(screen.getByRole("alert").textContent).toBe("The simulation model is still used by R2 and R10.");
    expect(rows(MODELS)).toEqual(["Green LED", "Spare LED"]);
  });

  it("T-PANEL-20 leave the open circuit alone when they are clicked", async () => {
    await openModels();
    act(() => openDocument({ type: "circuit", id: ITEMS.circuit }));
    fireEvent.click(rowOf(MODELS, "Green LED"));
    expect(workspace.get().document).toEqual({ type: "circuit", id: ITEMS.circuit });
  });
});
