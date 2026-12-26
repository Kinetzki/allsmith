import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, start, startWithFlatView, text } from "../../test/support/app";
import { board, electronics, ITEMS } from "../../test/support/electronics";
import { drawScenes, lendRenderer } from "../../test/support/flat";
import { submit, turnTo } from "../../test/support/form";
import type { FakeBackend } from "../dev/fakeBackend";
import type { Command, OpenedKicad, Project } from "../shared/contract";

const IMPORT = "Import KiCad project…";
const OPEN = "Open KiCad project…";

/** Answers like the app, which adds everything in one change. */
function lend(fake: FakeBackend, content: Partial<OpenedKicad> = {}, documents = electronics()): void {
  const { circuits, boards, symbols, footprints } = documents;
  fake.on("exchange_open_kicad", () => {
    const commands: Command[] = [
      ...symbols.map((symbol): Command => ({ type: "add_symbol", symbol })),
      ...footprints.map((footprint): Command => ({ type: "add_footprint", footprint })),
      ...circuits.map((circuit): Command => ({ type: "add_circuit", circuit })),
      ...boards.map((board): Command => ({ type: "add_board", board })),
    ];
    const outcome = fake.change("user", commands, "Import KiCad project");
    drawScenes(fake);
    return {
      outcome,
      circuit: circuits[0]?.id ?? null,
      board: boards[0]?.id ?? null,
      left_out: [],
      differences: [],
      ...content,
    };
  });
}

const view = () => screen.getByRole("application").getAttribute("aria-label");

const rowsOf = (table: string) =>
  within(within(dialog()).getByRole("table", { name: table }))
    .getAllByRole("row")
    .slice(1)
    .map((row) => within(row).getAllByRole("cell").map(({ textContent }) => textContent));

describe("a KiCad project", () => {
  it("T-PANEL-09 is shown with what was left out and where its schematic and board differ", async () => {
    const { fake } = await startWithFlatView(() => undefined);
    lend(fake, {
      left_out: [
        { file: "blinker.kicad_pcb", what: "teardrops", count: 12, line: 840 },
        { file: "power.kicad_sch", what: "teardrops", count: 1, line: 7 },
      ],
      differences: [
        { type: "property", reference: "R1", property: "value", circuit: "10k", board: "" },
        { type: "net", reference: "U1", pad: "3", circuit: "GND", board: null },
        { type: "only_in_circuit", reference: "R5" },
        { type: "only_on_board", reference: "H1" },
        { type: "no_footprint", reference: "C3", footprint: "Mine:C_Odd" },
      ],
    });
    await choose(IMPORT);
    expect(rowsOf("Left out")).toEqual([
      ["teardrops", "12", "blinker.kicad_pcb, line 840"],
      ["teardrops", "1", "power.kicad_sch, line 7"],
    ]);
    expect(rowsOf("Differences")).toEqual([
      ["R1, value", "10k", "none"],
      ["U1, pad 3", "GND", "not connected"],
      ["R5", "there", "missing, now beside the board"],
      ["H1", "missing", "there"],
      ["C3, footprint", "Mine:C_Odd", "missing, and not in the library"],
    ]);
    await answer("Close");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(view()).toBe("Page Main");
    await turnTo("Boards");
    expect(screen.getByRole("button", { name: "Blinker board" })).toBeDefined();
  });

  it("T-PANEL-09 that came over whole says so and needs no answer", async () => {
    const { fake } = await startWithFlatView(() => undefined);
    lend(fake);
    await choose(IMPORT);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("status")).toContain("Nothing was left out.");
    expect(view()).toBe("Page Main");
  });

  it("T-PANEL-09 gets a new project when none is open", async () => {
    lendRenderer();
    const prepare = (project: Project) => Object.assign(project, { parts: [], assemblies: [], drawings: [] });
    const fake = await start({ isOpen: false, prepare });
    lend(fake);
    await submit(OPEN);
    expect(callsOf(fake, "project_create", "exchange_open_kicad").map(([command]) => command)).toEqual([
      "project_create",
      "exchange_open_kicad",
    ]);
    expect(view()).toBe("Page Main");
  });

  it("is not asked for when the new project is cancelled", async () => {
    const fake = await start({ isOpen: false });
    fake.on("project_create", () => null);
    await submit(OPEN);
    expect(callsOf(fake, "exchange_open_kicad")).toEqual([]);
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
  });

  it("without a schematic shows its board", async () => {
    const { fake } = await startWithFlatView(() => undefined);
    lend(fake, {}, { circuits: [], boards: [board(ITEMS.board, "Antenna")], symbols: [], footprints: [] });
    await choose(IMPORT);
    expect(view()).toBe("Board Antenna");
  });

  it("T-PANEL-09 that is refused says why and changes nothing", async () => {
    const fake = await start();
    const message = "blinker.kicad_pcb cannot be read: line 12: a number is missing";
    fake.refuse("exchange_open_kicad", { code: "KICAD_UNREADABLE", message });
    await choose(IMPORT);
    expect(text("alert")).toContain(message);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("button", { name: "Nothing to undo" })).toHaveProperty("disabled", true);
  });

  it("that is not chosen after all leaves everything as it is", async () => {
    await start();
    await choose(IMPORT);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("alert") + text("status")).not.toContain("KiCad");
  });
});
