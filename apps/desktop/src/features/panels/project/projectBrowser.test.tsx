import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { electronics, ITEMS } from "../../../../test/support/electronics";
import { press, submit } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { id, IDS } from "../../../dev/sample";
import type { Command, Project } from "../../../shared/contract";
import { openDocument, workspace } from "../../../shared/state/workspace";
import { ProjectBrowser } from "./ProjectBrowser";

async function open(prepare: (project: Project) => void = (project) => Object.assign(project, electronics())) {
  const fake = await openSample(prepare);
  render(<ProjectBrowser />);
  await settle();
  return fake;
}

/** With symbols and footprints, which are closed at first. */
async function openAll(): Promise<FakeBackend> {
  const fake = await open();
  press("Show symbols and footprints");
  return fake;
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
  it("T-PANEL-05 lists each kind under its own heading, and none of them as a drawing", async () => {
    await open();
    expect(headings()).toEqual([
      "Project Bracket",
      "Parts",
      "Assemblies",
      "Drawings",
      "Circuits",
      "Boards",
      "Symbols and footprints",
    ]);
    expect(Object.fromEntries(headings().slice(1).map((title) => [title, rows(title ?? "")]))).toEqual({
      Parts: ["Bracket plate", "Pin block"],
      Assemblies: ["Bracket with pin"],
      Drawings: ["Bracket plate"],
      Circuits: ["Blinker"],
      Boards: ["Blinker board"],
      "Symbols and footprints": [],
    });
  });

  it("T-PANEL-05 lists symbols and footprints once they are asked for, until they are put away", async () => {
    await open();
    const button = () => screen.getByRole("button", { name: /symbols and footprints$/ });
    expect(button().getAttribute("aria-expanded")).toBe("false");
    press("Show symbols and footprints");
    expect(button().getAttribute("aria-expanded")).toBe("true");
    expect(rows("Symbols")).toEqual(["Resistor", "GND"]);
    expect(rows("Footprints")).toEqual(["R_0603", "MountingHole"]);
    press("Hide symbols and footprints");
    expect(rows("Symbols and footprints")).toEqual([]);
  });

  it("T-PANEL-05 marks the symbols and footprints that nothing uses", async () => {
    const fake = await openAll();
    const [symbol] = fake.project.symbols;
    if (symbol) await changeAs(fake, "agent", [{ type: "add_symbol", symbol: { ...symbol, id: id(800), name: "Spare" } }]);
    expect(unused("Symbols")).toEqual(["Spare"]);
    expect(unused("Footprints")).toEqual([]);
    await changeAs(fake, "agent", [{ type: "delete_circuit", circuit: ITEMS.circuit }]);
    expect(unused("Symbols")).toEqual(["Resistor", "GND", "Spare"]);
    expect(unused("Footprints")).toEqual(["R_0603", "MountingHole"]);
  });

  it("T-PANEL-05 has no heading for symbols and footprints as long as there are none", async () => {
    await open(() => undefined);
    expect(headings()).toEqual(["Project Bracket", "Parts", "Assemblies", "Drawings", "Circuits", "Boards"]);
  });

  it.each([
    ["Circuits", "Blinker", { type: "circuit", id: ITEMS.circuit }],
    ["Boards", "Blinker board", { type: "board", id: ITEMS.board }],
    ["Drawings", "Bracket plate", { type: "drawing", id: IDS.drawing }],
    ["Symbols", "Resistor", { type: "symbol", id: ITEMS.resistorSymbol }],
    ["Footprints", "R_0603", { type: "footprint", id: ITEMS.resistorFootprint }],
  ])("T-PANEL-05 opens from %s what is clicked, and marks it", async (title, name, document) => {
    await openAll();
    fireEvent.click(rowOf(title, name));
    expect(workspace.get().document).toEqual(document);
    expect(rowOf(title, name).getAttribute("aria-current")).toBe("true");
  });

  it("T-PANEL-05 offers to add only what can be drawn here", async () => {
    await open();
    const added = screen.getAllByRole("button", { name: /^New / }).map((button) => button.getAttribute("aria-label"));
    expect(added).toEqual(["New part", "New assembly", "New drawing", "New circuit", "New board: every circuit has one"]);
  });

  it("T-PANEL-05 adds a circuit with one page in A4, and opens it", async () => {
    const fake = await open();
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
    };
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[{ type: "add_circuit", circuit }]]);
    expect(rows("Circuits")).toEqual(["Blinker", "Circuit 1"]);
    expect(workspace.get().document).toEqual({ type: "circuit", id: fake.project.circuits[1]?.id });
  });

  it.each<[string, string, Command]>([
    ["Circuits", "Blinker", { type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" }],
    ["Boards", "Blinker board", { type: "rename_board", board: ITEMS.board, name: "Lamp" }],
  ])("T-PANEL-05 renames one of the %s", async (title, name, command) => {
    const fake = await open();
    press(`Rename ${name}`);
    const field = screen.getByRole("textbox", { name: `New name for ${name}` });
    fireEvent.change(field, { target: { value: "Lamp" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[command]]);
    expect(rows(title)).toEqual(["Lamp"]);
  });

  it("T-PANEL-05 has no way to rename a symbol or footprint", async () => {
    const fake = await openAll();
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
    const fake = await openAll();
    fireEvent.keyDown(rowOf(title, name), { key: "Delete" });
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[command]]);
    expect(rows(title)).not.toContain(name);
  });

  it("T-PANEL-05 leaves the project and says why when something is still used", async () => {
    const fake = await openAll();
    fake.refuse("change_apply", { code: "IN_USE", message: "the symbol is still used by R1, R2 and 1 more" });
    await submit("Delete Resistor");
    expect(screen.getByRole("alert").textContent).toBe("The symbol is still used by R1, R2 and 1 more.");
    expect(rows("Symbols")).toEqual(["Resistor", "GND"]);
  });

  it("T-PANEL-05 opens something else when the open circuit is deleted, which takes its board along", async () => {
    await open();
    act(() => openDocument({ type: "circuit", id: ITEMS.circuit }));
    await submit("Delete Blinker");
    expect(rows("Boards")).toEqual([]);
    expect(workspace.get().document).toEqual({ type: "part", id: IDS.bracket });
  });
});
