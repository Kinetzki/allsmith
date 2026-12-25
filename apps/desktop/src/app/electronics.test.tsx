import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onlyElectronics, start, startWithFlatView } from "../../test/support/app";
import { board, circuit, electronics, ITEMS, page } from "../../test/support/electronics";
import { click, fields, listed } from "../../test/support/flat";
import { submit } from "../../test/support/form";
import { key, mouseOver } from "../../test/support/mouse";
import { changeAs } from "../../test/support/open";
import { openTab } from "../../test/support/problems";
import { id } from "../dev/sample";

const PAGE = "Page Main";
const BOARD = "Board Blinker board";

const view = () => screen.getByRole("application").getAttribute("aria-label");
const row = (name: string) => screen.getByRole("button", { name });
const shownTab = () => screen.getByRole("tab", { selected: true }).textContent;

describe("circuits and boards in the window", () => {
  it("open the first circuit of a project that has nothing else", async () => {
    await startWithFlatView(onlyElectronics());
    expect(view()).toBe(PAGE);
    expect(row("Blinker").getAttribute("aria-current")).toBe("true");
  });

  it("open the first board when there is no circuit either", async () => {
    await startWithFlatView(onlyElectronics({ circuits: [] }));
    expect(view()).toBe(BOARD);
  });

  it("leave the first look to a part when there is one", async () => {
    await startWithFlatView((project) => Object.assign(project, electronics()));
    expect(view()).toBe("3D view");
  });

  it("follow a circuit that an agent adds to an empty project", async () => {
    const { fake } = await startWithFlatView(onlyElectronics({ circuits: [], boards: [], symbols: [], footprints: [] }));
    expect(screen.queryByRole("application")).toBeNull();
    const added = circuit(id(560), "Lamp", { pages: [page(id(561), "First")] });
    await changeAs(fake, "agent", [{ type: "add_circuit", circuit: added }]);
    expect(view()).toBe("Page First");
  });

  it("make way for the board when the open circuit is deleted, and for nothing in the end", async () => {
    const { fake } = await startWithFlatView(onlyElectronics({ boards: [board(ITEMS.board, "Blinker board")] }));
    await changeAs(fake, "agent", [{ type: "delete_circuit", circuit: ITEMS.circuit }]);
    expect(view()).toBe(BOARD);
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(screen.getByText("Add a part with the plus sign on the left to start modelling.")).toBeDefined();
  });

  it("clear their selection with Escape", async () => {
    const { renderer } = await startWithFlatView(onlyElectronics());
    await click(renderer, `unit:${ITEMS.r1}:1`);
    expect(fields()[0]).toEqual(["Reference", "R1"]);
    fireEvent.keyDown(screen.getByRole("application"), { key: "Escape" });
    expect(listed()).toHaveLength(3);
    expect(renderer.last("setHighlight")?.[1]).toEqual([]);
  });

  it("leave Escape to the tool that has something in hand, on a page and on a board", async () => {
    await startWithFlatView(onlyElectronics());
    await submit("Blinker board");
    const pressed = (name: string) => row(name).getAttribute("aria-pressed");
    await key("x");
    expect(pressed("Track")).toBe("true");
    await key("Escape");
    expect([pressed("Track"), pressed("Select")]).toEqual(["false", "true"]);
  });

  it.each(["E", "a double click"])("T-CIRCUITUI-01: open the first field of what is selected with %s", async (way) => {
    const { renderer } = await startWithFlatView(onlyElectronics());
    const mouse = mouseOver(renderer);
    await openTab("Problems");
    if (way === "E") {
      await mouse.click([100, 100], `unit:${ITEMS.r1}:1`);
      expect(shownTab()).toBe("Problems");
      await key("e");
    } else await mouse.doubleClick([100, 100], `unit:${ITEMS.r1}:1`);
    expect(shownTab()).toBe("Details");
    const reference = screen.getByLabelText<HTMLInputElement>("Reference");
    expect(document.activeElement).toBe(reference);
    // Typing replaces what is there.
    expect([reference.selectionStart, reference.selectionEnd]).toEqual([0, 2]);
  });

  it("end the selection when another document is opened", async () => {
    const { renderer } = await startWithFlatView(onlyElectronics());
    await click(renderer, `unit:${ITEMS.r1}:1`);
    await submit("Blinker board");
    await submit("Blinker");
    expect(listed()).toHaveLength(3);
  });

  it.each(["Blinker", "Blinker board"])("offer no export of solids for %s", async (name) => {
    await startWithFlatView(onlyElectronics());
    await submit(name);
    fireEvent.click(row("File"));
    const disabled = ["Export STEP…", "Export STL…", "Import STEP into this part…"].map(
      (entry) => screen.getByText(entry).closest("button")?.disabled,
    );
    expect(disabled).toEqual([true, true, true]);
  });

  it("keep the panels working without a renderer", async () => {
    const fake = await start({ prepare: onlyElectronics() });
    expect(screen.getByText("The view is not available")).toBeDefined();
    await submit("R10 1k");
    expect(fields()[0]).toEqual(["Reference", "R10"]);
    expect(fake.count("flat_scene_changes")).toBe(0);
  });

  it("go back a step with undo, on the page and in the list", async () => {
    const { fake } = await startWithFlatView(onlyElectronics());
    await changeAs(fake, "user", [{ type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" }]);
    expect(row("Lamp")).toBeDefined();
    const before = fake.count("flat_scene_changes");
    await act(async () => fireEvent.keyDown(window, { key: "z", ctrlKey: true }));
    await changeAs(fake, "user", [{ type: "rename_project", name: "Lights" }]);
    expect(row("Blinker")).toBeDefined();
    expect(fake.count("flat_scene_changes")).toBe(before + 1);
  });
});
