import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, choose, dialog, onlyElectronics, start, startWithFlatView, text } from "../../test/support/app";
import { BOARD, CIRCUIT } from "../../test/support/electronics";
import { holdBack, press, turnTo } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { OPEN, spoil } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import type { Exported, LeftOut } from "../shared/contract";

const SAVE = "Save as KiCad project…";
const PDF = "Export schematic as PDF…";
const AGAIN = "Choose another folder…";
const SAVED = "The KiCad project is saved in C:\\Projects\\Bracket\\Blinker";
const FOREIGN =
  "D:\\KiCad\\Blinker is not replaced, because other programs have written files in it, such as Blinker.kicad_prl";

const exported = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "exchange_export").map(({ args }) => args);
const question = () => screen.queryByRole("dialog");
const heading = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;
const refuseForeign = (fake: FakeBackend) =>
  fake.refuse("exchange_export", { code: "FILE_EXISTS", message: FOREIGN, details: { foreign: ["Blinker.kicad_prl"] } });

/** What of the File menu can be chosen. */
function offered(...entries: string[]): string[] {
  fireEvent.click(screen.getByRole("button", { name: "File" }));
  const found = entries.filter((entry) => screen.getByText(entry).closest("button")?.disabled === false);
  fireEvent.click(screen.getByRole("button", { name: "File" }));
  return found;
}

async function open(document: "Blinker" | "Blinker board"): Promise<FakeBackend> {
  const { fake } = await startWithFlatView(onlyElectronics());
  await turnTo(document === "Blinker" ? "Circuits" : "Boards");
  return fake;
}

describe("T-PANEL-10 a circuit and a board for others", () => {
  it("T-PANEL-10 are offered only for what is open", async () => {
    await start();
    expect(offered(SAVE, PDF)).toEqual([]);
  });

  it.each([
    ["Blinker", CIRCUIT, [SAVE, PDF]],
    ["Blinker board", BOARD, [SAVE]],
  ] as const)("T-PANEL-10 %s is saved as a KiCad project", async (name, target, entries) => {
    const fake = await open(name);
    expect(offered(SAVE, PDF)).toEqual(entries);
    await choose(SAVE);
    expect(exported(fake)).toEqual([{ target, format: "kicad", despiteProblems: false }]);
    expect(question()).toBeNull();
    expect(text("status")).toContain(SAVED);
  });

  it("T-PANEL-10 a schematic becomes a PDF file", async () => {
    const fake = await open("Blinker");
    await choose(PDF);
    expect(exported(fake)).toEqual([{ target: CIRCUIT, format: "pdf", despiteProblems: false }]);
    expect(text("status")).toContain("Exported to C:\\Projects\\Bracket\\schematic.pdf");
  });

  it("T-PANEL-10 a board with errors is saved for KiCad all the same", async () => {
    const fake = await open("Blinker board");
    await spoil(fake, BOARD, [OPEN]);
    await choose(SAVE);
    expect(text("status")).toContain(SAVED);
  });

  it("T-PANEL-10 nothing is said when no folder is chosen", async () => {
    const fake = await open("Blinker");
    fake.on("exchange_export", () => null);
    await choose(SAVE);
    expect(question()).toBeNull();
    expect(text("status")).not.toContain("KiCad");
    expect(text("alert")).toBe("");
  });

  it("T-PANEL-10 what KiCad has no place for is listed", async () => {
    const fake = await open("Blinker");
    const left_out: LeftOut[] = [{ file: "Blinker.kicad_sch", what: "notes on nets", count: 3, line: 0 }];
    const saved: Exported = { path: "D:\\KiCad\\Blinker", unknown_heights: [], boxes: [], left_out, without_number: [], by_hand: [], copper: null, too_fine: { total: 0, worst: [] }, switched_off: [] };
    fake.on("exchange_export", () => saved);
    await choose(SAVE);
    expect(heading()).toBe("The KiCad project is saved, with these remarks");
    const table = within(dialog()).getByRole("table", { name: "KiCad has no place for these things" });
    expect(within(table).getAllByRole("row").map((row) => [...row.children].map(({ textContent }) => textContent))).toEqual([
      ["What", "Times", "Missing in"],
      ["notes on nets", "3", "Blinker.kicad_sch"],
    ]);
    expect(dialog().textContent).toContain("The KiCad project is in D:\\KiCad\\Blinker.");
    await answer("Close");
    expect(question()).toBeNull();
  });
});

describe("T-PANEL-10 a folder that is refused", () => {
  it("T-PANEL-10 is named with the reason, and another one can be chosen", async () => {
    const fake = await open("Blinker board");
    refuseForeign(fake);
    await choose(SAVE);
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${FOREIGN}.`);
    expect(dialog().textContent).toContain("Only a folder whose files are all as allsmith saved them can be replaced.");
    expect(document.activeElement?.textContent).toBe(AGAIN);
    fake.off("exchange_export");
    await answer(AGAIN);
    const asked = { target: BOARD, format: "kicad", despiteProblems: false };
    expect(exported(fake)).toEqual([asked, asked]);
    expect(question()).toBeNull();
    expect(text("status")).toContain(SAVED);
  });

  it("T-PANEL-10 stays named when the next choice is cancelled, and changes with the next refusal", async () => {
    const fake = await open("Blinker");
    refuseForeign(fake);
    await choose(SAVE);
    fake.on("exchange_export", () => null);
    await answer(AGAIN);
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${FOREIGN}.`);
    fake.refuse("exchange_export", { code: "SAVE_FAILED", message: "could not access E:\\Blinker" });
    await answer(AGAIN);
    expect(within(dialog()).getByRole("alert").textContent).toBe("Could not access E:\\Blinker.");
    expect(dialog().textContent).not.toContain("as allsmith saved them");
    await answer("Cancel");
    expect(question()).toBeNull();
    expect(exported(fake)).toHaveLength(3);
  });

  it("T-PANEL-10 cannot be asked for twice at once", async () => {
    const fake = await open("Blinker");
    refuseForeign(fake);
    await choose(SAVE);
    const release = holdBack(fake, "exchange_export", () => null);
    press(AGAIN);
    press(AGAIN);
    await release();
    await settle();
    expect(exported(fake)).toHaveLength(2);
  });

  it("T-PANEL-10 is not blamed when something else is wrong", async () => {
    const fake = await open("Blinker board");
    refuseForeign(fake);
    await choose(SAVE);
    fake.refuse("exchange_export", { code: "NOT_FOUND", message: "the exported item no longer exists" });
    await answer(AGAIN);
    expect(question()).toBeNull();
    expect(text("alert")).toContain("The exported item no longer exists.");
  });
});
