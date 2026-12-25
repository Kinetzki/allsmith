import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD } from "../../../../test/support/electronics";
import { fill, press, submit } from "../../../../test/support/form";
import { accepted, HOLES, NEAR, OPEN, openList, problem, row, spoil, tab, TOUCHING } from "../../../../test/support/problems";

const focused = () => document.activeElement;
const key = (name: string) => fireEvent.keyDown(focused() ?? document.body, { key: name });

/** Enter and the space bar click a button by themselves in a browser, so that a test only has to focus it. */
function choose(start: string): void {
  row(start).focus();
  fireEvent.click(row(start));
}

describe("the tabs with the keyboard", () => {
  it.each(["ArrowLeft", "ArrowRight"])("change with %s, which takes the focus along", async (name) => {
    await openList(BOARD);
    tab("Problems").focus();
    key(name);
    expect(focused()).toBe(tab("Details"));
    expect(screen.getByRole("tabpanel").textContent).toBe("The details");
    key(name);
    expect(focused()).toBe(tab("Problems"));
    expect([tab("Details").tabIndex, tab("Problems").tabIndex]).toEqual([-1, 0]);
  });
});

describe("the list with the keyboard", () => {
  it("goes from row to row with the arrows, also from rule to rule, and stops at both ends", async () => {
    await openList(BOARD, [TOUCHING, OPEN, HOLES]);
    row("The track of LED").focus();
    const path = ["ArrowUp", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"].map((name) => {
      key(name);
      return focused()?.textContent;
    });
    expect(path).toEqual([
      "The track of LED touches R1.F.Cu",
      "R1 still has to be connected to R2.",
      "The holes of two vias are too close.",
      "The holes of two vias are too close.",
      "R1 still has to be connected to R2.",
    ]);
  });

  it("leaves the arrows to the note while one is written", async () => {
    await openList(BOARD, [TOUCHING, OPEN]);
    choose("The track of LED");
    press("Accept…");
    const field = screen.getByLabelText("Note");
    expect(fireEvent.keyDown(field, { key: "ArrowDown" })).toBe(true);
    expect(focused()).toBe(field);
  });

  it("goes on with the next row when a problem was accepted, then with the last one, then with the list", async () => {
    await openList(BOARD, [TOUCHING, NEAR, HOLES]);
    const accept = async (start: string) => {
      choose(start);
      press("Accept…");
      fill("Note", "Fine.");
      await submit("Accept");
    };
    await accept("The via of GND");
    expect(focused()).toBe(row("The holes"));
    await accept("The holes");
    expect(focused()).toBe(row("The track of LED"));
    await accept("The track of LED");
    expect(focused()).toBe(screen.getByRole("tabpanel").firstElementChild);
  });

  it("goes back to the row when the note is given up", async () => {
    await openList(BOARD, [TOUCHING, NEAR]);
    choose("The via of GND");
    press("Accept…");
    key("Escape");
    await Promise.resolve();
    expect(focused()).toBe(row("The via of GND"));
  });

  it("stays at the row when others come and go", async () => {
    const { fake } = await openList(BOARD, [TOUCHING, NEAR, HOLES]);
    row("The via of GND").focus();
    await spoil(fake, BOARD, [OPEN, NEAR]);
    expect(focused()).toBe(row("The via of GND"));
  });

  it("does not come back to the list when the user has gone elsewhere meanwhile", async () => {
    const { fake } = await openList(BOARD, [TOUCHING, NEAR]);
    row("The via of GND").focus();
    tab("Problems").focus();
    await spoil(fake, BOARD, [TOUCHING]);
    expect(focused()).toBe(tab("Problems"));
  });

  it.each([60, 600])("goes on with the first of the rows that Show more brings of %i", async (amount) => {
    const tracks = Array.from({ length: amount }, (_, index) => problem({ items: [`track:${index}`], text: `track ${index}` }));
    await openList(BOARD, [...tracks, accepted(OPEN)]);
    const more = screen.getByText("Show more");
    more.focus();
    fireEvent.click(more);
    await Promise.resolve();
    expect(focused()?.textContent).toBe("Track 50.");
  });
});
