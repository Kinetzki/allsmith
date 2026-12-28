import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, choose, dialog, onlyElectronics, start, text } from "../../test/support/app";
import { BOARD, CIRCUIT } from "../../test/support/electronics";
import { turnTo } from "../../test/support/form";
import { spoil, TOUCHING } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import type { Exported, Problem } from "../shared/contract";

const EXPORT = "Export for JLCPCB…";
const FOLDER = "C:\\Projects\\Bracket\\board JLCPCB";
const ASKED = { target: BOARD, format: "jlcpcb", despiteProblems: false };
const ANYWAY = { ...ASKED, despiteProblems: true };

const exported = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "exchange_export").map(({ args }) => args);
const question = () => screen.queryByRole("dialog");
const title = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;
const headings = () => within(dialog()).queryAllByRole("heading", { level: 3 }).map(({ textContent }) => textContent);

async function openBoard(ofBoard: Problem[] = []): Promise<FakeBackend> {
  const fake = await start({ prepare: onlyElectronics() });
  await spoil(fake, CIRCUIT, []);
  await spoil(fake, BOARD, ofBoard);
  await turnTo("Boards");
  return fake;
}

function finishWith(fake: FakeBackend, without_number: string[]): void {
  const files: Exported = { path: FOLDER, unknown_heights: [], boxes: [], left_out: [], without_number };
  fake.on("exchange_export", () => files);
}

describe("T-BOARDUI-09 exporting for JLCPCB", () => {
  it("T-BOARDUI-09 is offered for an open board only", async () => {
    await start({ prepare: onlyElectronics() });
    const isOffered = () => {
      fireEvent.click(screen.getByRole("button", { name: "File" }));
      const entry = screen.getByText(EXPORT).closest("button");
      fireEvent.click(screen.getByRole("button", { name: "File" }));
      return entry?.disabled === false;
    };
    expect(isOffered()).toBe(false);
    await turnTo("Boards");
    expect(isOffered()).toBe(true);
  });

  it("T-BOARDUI-09 says where the files are, what has no order number, and what to check", async () => {
    const fake = await openBoard();
    finishWith(fake, ["C7", "R1", "R2", "R10"]);
    await choose(EXPORT);
    expect(exported(fake)).toEqual([ASKED]);
    expect(title()).toBe("The files for JLCPCB are ready");
    expect(headings()).toEqual(["Without an order number: C7, R1 and 2 more", "Before you pay"]);
    const said = dialog().textContent;
    expect(said).toContain(FOLDER);
    expect(said).toContain("Choose their parts on JLCPCB's page. Or give them the field LCSC Part # with a number such as C25804");
    expect(said).toContain("Check that each part lies on its pads, with pin 1 and plus at their marks.");
    expect(said).toContain("give its component the field JLCPCB turn");
    await answer("Close");
    expect(question()).toBeNull();
  });

  it("T-BOARDUI-09 speaks of one component as of one", async () => {
    const fake = await openBoard();
    finishWith(fake, ["U1"]);
    await choose(EXPORT);
    expect(headings()[0]).toBe("Without an order number: U1");
    expect(dialog().textContent).toContain("Choose its part on JLCPCB's page. Or give it the field");
  });

  it("T-BOARDUI-09 says nothing of order numbers when all are there", async () => {
    const fake = await openBoard();
    finishWith(fake, []);
    await choose(EXPORT);
    expect(headings()).toEqual(["Before you pay"]);
    expect(dialog().textContent).not.toContain("LCSC");
  });

  it("T-BOARDUI-09 asks before a board with errors is exported", async () => {
    const fake = await openBoard([TOUCHING]);
    await choose(EXPORT);
    expect(title()).toBe("This board has 1 error");
    await answer("Export anyway");
    expect(exported(fake)).toEqual([ASKED, ANYWAY]);
    expect(title()).toBe("The files for JLCPCB are ready");
  });

  it("T-BOARDUI-09 lets the user choose another folder for a refused one, still despite the errors", async () => {
    const fake = await openBoard([TOUCHING]);
    await choose(EXPORT);
    fake.refuse("exchange_export", { code: "FILE_EXISTS", message: `${FOLDER} exists already` });
    await answer("Export anyway");
    expect(title()).toBe("The files for JLCPCB are not saved yet");
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${FOLDER} exists already.`);
    fake.off("exchange_export");
    await answer("Choose another folder…");
    expect(exported(fake)).toEqual([ASKED, ANYWAY, ANYWAY]);
    expect(title()).toBe("The files for JLCPCB are ready");
  });

  it("T-BOARDUI-09 names a component whose turn is no angle, and does not blame the folder", async () => {
    const fake = await openBoard();
    const message = 'U1 has the JLCPCB turn "left", which is not an angle in degrees';
    fake.refuse("exchange_export", { code: "INVALID_ARGS", message, details: { reference: "U1" } });
    await choose(EXPORT);
    expect(question()).toBeNull();
    expect(text("alert")).toContain(`${message}.`);
  });

  it("T-BOARDUI-09 says nothing when no folder is chosen", async () => {
    const fake = await openBoard();
    fake.on("exchange_export", () => null);
    const before = [text("status"), text("alert")];
    await choose(EXPORT);
    expect(question()).toBeNull();
    expect([text("status"), text("alert")]).toEqual(before);
  });
});
