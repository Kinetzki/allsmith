import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT } from "../../../../test/support/electronics";
import { fill, holdBack, press, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { accepted, HOLES, NEAR, OPEN, openList, outline, row, TOUCHING } from "../../../../test/support/problems";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { CheckedItem } from "../../../shared/contract";
import { undo } from "../../../shared/state/session";

const OPEN_LINES = ["Open connection 1", "R1 still has to be connected to R2."];
const TOUCHING_LINES = ["Copper too close 1", "The track of LED touches R1. | F.Cu"];

const sent = (fake: FakeBackend, command: string) => fake.calls.filter((call) => call.command === command).map(({ args }) => args);
const note = () => screen.getByLabelText<HTMLInputElement>("Note");
const lineOf = (start: string) => within(row(start).closest("li")!);

/** Unfolds a problem and asks to accept it. */
function startAccepting(start: string): void {
  fireEvent.click(row(start));
  press("Accept…");
}

describe.each<[string, CheckedItem]>([
  ["circuit", CIRCUIT],
  ["board", BOARD],
])("T-PANEL-08 accepting a problem of a %s", (_, item) => {
  it("T-PANEL-08 needs a note, and sets the problem apart", async () => {
    const { fake } = await openList(item, [TOUCHING, OPEN]);
    startAccepting("R1 still");
    expect(document.activeElement).toBe(note());
    expect(screen.getByText("The problem no longer counts until one of its items changes.")).toBeDefined();

    fill("Note", "  ");
    await submit("Accept");
    expect(screen.getByRole("alert").textContent).toBe("Enter a note.");
    expect(sent(fake, "change_accept_problem")).toEqual([]);

    fill("Note", " Joined by a wire. ");
    await submit("Accept");
    const { rule, items } = OPEN;
    expect(sent(fake, "change_accept_problem")).toEqual([{ item, rule, items, note: "Joined by a wire." }]);
    expect(outline()).toEqual(["Errors (1)", ...TOUCHING_LINES, "Accepted (1)"]);
    expect(screen.queryByLabelText("Note")).toBeNull();
    press("Accepted (1)");
    expect(outline().slice(-2)).toEqual(OPEN_LINES);
    expect(lineOf("R1 still").getByText("Joined by a wire.")).toBeDefined();
  });

  it("T-PANEL-08 can be taken back", async () => {
    const { fake } = await openList(item, [TOUCHING, accepted(OPEN)]);
    press("Accepted (1)");
    await submit("Take back");
    const { rule, items } = OPEN;
    expect(sent(fake, "change_take_back_accepted")).toEqual([{ item, rule, items }]);
    expect(outline()).toEqual(["Errors (2)", ...TOUCHING_LINES, ...OPEN_LINES]);
  });

  it("T-PANEL-08 is one step for undo", async () => {
    await openList(item, [TOUCHING]);
    startAccepting("The track of LED");
    fill("Note", "It works.");
    await submit("Accept");
    expect(outline()).toEqual(["Accepted (1)"]);
    await act(undo);
    await settle();
    expect(outline()).toEqual(["Errors (1)", ...TOUCHING_LINES]);
  });
});

describe("the form for a note", () => {
  it("changes nothing in the list before the app has agreed, and asks it only once", async () => {
    const { fake } = await openList(BOARD, [TOUCHING]);
    const agree = holdBack(fake, "change_accept_problem", () =>
      fake.change("user", [
        {
          type: "edit_board",
          board: BOARD.id,
          edits: [{ type: "accept_problem", problem: { rule: TOUCHING.rule, items: TOUCHING.items, looks: "", note: "Fine." } }],
        },
      ]),
    );
    startAccepting("The track of LED");
    fill("Note", "Fine.");
    await submit("Accept");
    await submit("Accept");
    expect(outline()).toEqual(["Errors (1)", ...TOUCHING_LINES]);
    expect(note().value).toBe("Fine.");
    await agree();
    await settle();
    expect(outline()).toEqual(["Accepted (1)"]);
    expect(fake.count("change_accept_problem")).toBe(1);
  });

  it("says at the row why the app refused, and keeps the note", async () => {
    const { fake } = await openList(BOARD, [TOUCHING, NEAR]);
    startAccepting("The via of GND");
    fill("Note", "Fine.");
    fake.refuse("change_accept_problem", { code: "NOT_FOUND", message: "this problem no longer exists" });
    await submit("Accept");
    expect(lineOf("The via of GND").getByRole("alert").textContent).toBe("This problem no longer exists.");
    expect(note().value).toBe("Fine.");
  });

  it("takes no more than 1,000 characters", async () => {
    await openList(BOARD, [TOUCHING]);
    startAccepting("The track of LED");
    expect(note().maxLength).toBe(1000);
  });

  it.each([
    ["Escape", () => fireEvent.keyDown(note(), { key: "Escape" })],
    ["Cancel", () => press("Cancel")],
  ])("closes with %s and forgets the note", async (_, close) => {
    const { fake } = await openList(BOARD, [TOUCHING]);
    startAccepting("The track of LED");
    fill("Note", "Fine.");
    close();
    expect(screen.queryByLabelText("Note")).toBeNull();
    press("Accept…");
    expect(note().value).toBe("");
    expect(fake.count("change_accept_problem")).toBe(0);
  });

  it("is offered only for the chosen problem, and stays open while the user looks at another", async () => {
    await openList(BOARD, [TOUCHING, NEAR]);
    expect(screen.queryByRole("button", { name: "Accept…" })).toBeNull();
    startAccepting("The track of LED");
    fill("Note", "Fine.");
    fireEvent.click(row("The via of GND"));
    expect(lineOf("The via of GND").getByRole("button", { name: "Accept…" })).toBeDefined();
    expect(lineOf("The track of LED").getByLabelText<HTMLInputElement>("Note").value).toBe("Fine.");
  });
});

describe("what was accepted", () => {
  it("stays accepted, and says at the row why, when it cannot be taken back", async () => {
    const { fake } = await openList(BOARD, [accepted(HOLES), accepted(OPEN)]);
    press("Accepted (2)");
    fake.refuse("change_take_back_accepted", { code: "RECOVERY_PENDING", message: "the unsaved work comes first" });
    fireEvent.click(lineOf("R1 still").getByRole("button", { name: "Take back" }));
    await settle();
    expect(lineOf("R1 still").getByRole("alert").textContent).toBe("The unsaved work comes first.");
    expect(outline()[0]).toBe("Accepted (2)");
  });
});
