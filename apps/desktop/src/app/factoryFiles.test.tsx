import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, choose, dialog, onlyElectronics, start, text } from "../../test/support/app";
import { BOARD, CIRCUIT } from "../../test/support/electronics";
import { submit } from "../../test/support/form";
import { accepted, HOLES, OPEN, outline, problem, spoil, TOUCHING } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import type { Problem } from "../shared/contract";

const EXPORT = "Export factory files…";
const EXPORTED = "Exported to C:\\Projects\\Bracket\\board.zip";
const ASKED = { target: BOARD, format: "fabrication", despiteProblems: false };

const exported = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "exchange_export").map(({ args }) => args);
const question = () => screen.queryByRole("dialog");
const listed = () =>
  within(dialog()).queryAllByRole("listitem").map((item) => [...item.children].map(({ textContent }) => textContent));

async function openBoard(ofBoard: Problem[], ofCircuit: Problem[] = []): Promise<FakeBackend> {
  const fake = await start({ prepare: onlyElectronics() });
  await spoil(fake, CIRCUIT, ofCircuit);
  await spoil(fake, BOARD, ofBoard);
  await submit("Blinker board");
  return fake;
}

describe("T-BOARDUI-06 exporting factory files", () => {
  it("T-BOARDUI-06 is offered for an open board only", async () => {
    await start({ prepare: onlyElectronics() });
    const isOffered = () => {
      fireEvent.click(screen.getByRole("button", { name: "File" }));
      const entry = screen.getByText(EXPORT).closest("button");
      fireEvent.click(screen.getByRole("button", { name: "File" }));
      return entry?.disabled === false;
    };
    expect(isOffered()).toBe(false);
    await submit("Blinker board");
    expect(isOffered()).toBe(true);
  });

  it("T-BOARDUI-06 goes ahead when there are no errors, and says where the file is", async () => {
    const fake = await openBoard([HOLES, accepted(OPEN)], [HOLES]);
    await choose(EXPORT);
    expect(question()).toBeNull();
    expect(exported(fake)).toEqual([ASKED]);
    expect(text("status")).toContain(EXPORTED);
  });

  it("T-BOARDUI-06 lists the errors of board and circuit first", async () => {
    const fake = await openBoard([HOLES, TOUCHING, OPEN], [{ ...OPEN, text: "pin 2 of R1 is not connected" }]);
    await choose(EXPORT);
    expect(within(dialog()).getByRole("heading", { level: 2 }).textContent).toBe("This board has 3 errors");
    expect(listed()).toEqual([
      ["Copper too close", "The track of LED touches R1."],
      ["Open connection", "R1 still has to be connected to R2."],
      ["Open connection", "Pin 2 of R1 is not connected."],
    ]);
    expect(within(dialog()).getAllByRole("button").map(({ textContent }) => textContent)).toEqual([
      "Export anyway",
      "Cancel",
      "Show problems",
    ]);
    expect(document.activeElement?.textContent).toBe("Show problems");
    expect(within(dialog()).queryByText(/ more$/)).toBeNull();
    expect(exported(fake)).toEqual([ASKED]);
    expect(text("status")).not.toContain("Exported");
  });

  it("T-BOARDUI-06 says how many there are beyond the first ones", async () => {
    await openBoard(Array.from({ length: 32 }, (_, index) => problem({ items: [`track:${index}`], text: `track ${index}` })));
    await choose(EXPORT);
    expect(dialog().textContent).toContain("This board has 32 errors");
    expect(listed()).toHaveLength(20);
    expect(within(dialog()).getByText("and 12 more")).toBeDefined();
  });

  it("T-BOARDUI-06 exports anyway when told to", async () => {
    const fake = await openBoard([TOUCHING]);
    await choose(EXPORT);
    expect(dialog().textContent).toContain("This board has 1 error");
    await answer("Export anyway");
    expect(exported(fake)).toEqual([ASKED, { ...ASKED, despiteProblems: true }]);
    expect(question()).toBeNull();
    expect(text("status")).toContain(EXPORTED);
  });

  it.each<[string, () => unknown]>([
    ["Cancel", () => answer("Cancel")],
    ["Escape", () => fireEvent(dialog(), new Event("cancel", { cancelable: true }))],
  ])("T-BOARDUI-06 exports nothing after %s", async (_, giveUp) => {
    const fake = await openBoard([TOUCHING]);
    await choose(EXPORT);
    await giveUp();
    expect(question()).toBeNull();
    expect(exported(fake)).toEqual([ASKED]);
    expect(text("status")).not.toContain("Exported");
  });

  it.each<[string, string, Problem[], Problem[]]>([
    ["board", "Blinker board", [TOUCHING, HOLES], [OPEN]],
    ["circuit when only that has errors", "Blinker", [HOLES, accepted(OPEN)], [TOUCHING]],
  ])("T-BOARDUI-06 shows the list of the %s", async (_, name, ofBoard, ofCircuit) => {
    const fake = await openBoard(ofBoard, ofCircuit);
    await choose(EXPORT);
    await answer("Show problems");
    expect(question()).toBeNull();
    expect(screen.getByRole("button", { name }).getAttribute("aria-current")).toBe("true");
    expect(outline().slice(0, 2)).toEqual(["Errors (1)", "Copper too close 1"]);
    expect(exported(fake)).toEqual([ASKED]);
  });

  it("T-BOARDUI-06 is refused like anything else when the board has no outline", async () => {
    const fake = await openBoard([TOUCHING]);
    await submit("Blinker board");
    fake.change("user", [{ type: "edit_board", board: BOARD.id, edits: [{ type: "set_outline", outline: { type: "none" } }] }]);
    await choose(EXPORT);
    expect(question()).toBeNull();
    expect(text("alert")).toContain("The board has no outline: nothing is drawn yet.");
  });

  it("T-BOARDUI-06 says nothing when no file is chosen", async () => {
    const fake = await openBoard([]);
    fake.on("exchange_export", () => null);
    const before = [text("status"), text("alert")];
    await choose(EXPORT);
    expect(question()).toBeNull();
    expect([text("status"), text("alert")]).toEqual(before);
  });
});
