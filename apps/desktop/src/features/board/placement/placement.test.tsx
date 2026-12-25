import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { AT_R1, openBoard, place, R1, R10, shownBoard, TRACK } from "../../../../test/support/boardPage";
import { component, ITEMS } from "../../../../test/support/electronics";
import { click } from "../../../../test/support/flat";
import { holdBack, press, submit } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { ComponentId, Project } from "../../../shared/contract";

const note = () => screen.queryByRole("region", { name: "Suggested places" });
const said = () => [...(note()?.querySelectorAll("p") ?? [])].map(({ textContent }) => textContent);

const inToolbar = () => within(screen.getByRole("toolbar", { name: "Board" }));
const tool = () => inToolbar().getByRole<HTMLButtonElement>("button", { name: /^(Suggest places|Placing…)/ });
const besideTheList = () =>
  within(screen.getByRole("region", { name: /^Components/ })).getByRole<HTMLButtonElement>("button", { name: /^(Suggest places|Placing…)/ });

async function suggest(button = tool()): Promise<void> {
  act(() => button.click());
  await settle();
  await settle();
}

const asked = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "change_arrange").map(({ args }) => args.components as ComponentId[] | null);

const placed = () => shownBoard().placements.map(({ component }) => component);

/** More resistors that lie beside the board, from R20 on. */
const waiting = (amount: number) => ({ circuits: [circuit] }: Project) => {
  const ids = Array.from({ length: amount }, (_, index) => `00000000-0000-4000-8000-0000000007${String(index).padStart(2, "0")}`);
  circuit?.components.push(...ids.map((id, index) => component(id, `R${20 + index}`)));
};

/** Room for so many components, in one row. */
const roomFor = (amount: number) => ({ boards: [board] }: Project) => {
  if (!board) return;
  board.outline = { type: "own", shapes: [{ type: "rectangle", from: [0, 0], to: [5 * amount + 5, 10] }] };
};

describe("R30 suggested places", () => {
  it("are for all components without a place when none is selected", async () => {
    const { fake } = await openBoard(waiting(2));
    expect(tool().title).toBe("Suggest places for the 3 components without one");
    await suggest();
    expect(asked(fake)).toEqual([null]);
    expect(said()).toEqual(["3 components placed."]);
    expect(placed()).toHaveLength(4);
    expect(within(screen.getByRole("region", { name: /^Components/ })).queryByRole("button", { name: "Place R10" })).toBeNull();
  });

  it("are offered beside the list of those that wait for a place", async () => {
    const { fake } = await openBoard();
    await suggest(besideTheList());
    expect(asked(fake)).toEqual([null]);
    expect(said()).toEqual(["1 component placed."]);
    expect(placed()).toEqual([ITEMS.r1, ITEMS.r10]);
  });

  it("are for the components that are selected, also when these have a place", async () => {
    const { fake, renderer } = await openBoard();
    await click(renderer, R1);
    expect(tool()).toMatchObject({ title: "Suggest a place for R1", textContent: "Suggest places (1)" });
    await click(renderer, R10, { ctrlKey: true });
    await click(renderer, TRACK, { ctrlKey: true });
    expect(tool()).toMatchObject({ title: "Suggest places for the 2 selected", textContent: "Suggest places (2)" });
    await suggest();
    expect(asked(fake).map((ids) => ids?.toSorted())).toEqual([[ITEMS.r1, ITEMS.r10]]);
    expect(said()).toEqual(["2 components placed."]);
  });

  it("cannot be asked for when every component has a place", async () => {
    await openBoard(place(ITEMS.r10, 30, 10));
    expect(tool()).toMatchObject({
      disabled: true,
      title: "Every component with a footprint has a place. Select those that are to get a new one.",
    });
  });

  it("cannot be asked for when every component has a footprint and a place", async () => {
    await openBoard(place(ITEMS.r10, 30, 10), ({ circuits: [circuit] }) => {
      const r2 = circuit?.components.find(({ id }) => id === ITEMS.r2);
      if (r2) circuit?.components.splice(circuit.components.indexOf(r2), 1);
    });
    expect(tool()).toMatchObject({ title: "Every component has a place. Select those that are to get a new one." });
  });

  it.each<[number, string[]]>([
    [2, ["2 components placed.", "No room for R20. It still lies beside the board."]],
    [0, ["No room for R1, R10 and R20. They still lie beside the board."]],
  ])("name those without room on a board for %i", async (room, sentences) => {
    await openBoard(waiting(1), roomFor(room), ({ boards: [board] }) => {
      if (board) board.placements = [];
    });
    await suggest();
    expect(said()).toEqual(sentences);
  });

  it("name the first and count the rest of many without room", async () => {
    await openBoard(waiting(5), roomFor(0));
    await suggest();
    expect(said()).toEqual(["No room for R10, R20 and 4 more. They still lie beside the board."]);
    expect(note()?.title).toBe("R10, R20, R21, R22, R23, R24");
    expect(within(note()!).queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("leave a component where it was when it finds no other room", async () => {
    const { renderer } = await openBoard(roomFor(0));
    await click(renderer, R1);
    await suggest();
    expect(said()).toEqual(["No room for R1. It stays where it was."]);
    expect(shownBoard().placements[0]?.at).toEqual(AT_R1);
  });

  it("leave locked components alone, and say so", async () => {
    const { fake, renderer } = await openBoard(place(ITEMS.r1, ...AT_R1, { locked: true }));
    await click(renderer, R1);
    await suggest();
    expect(asked(fake)).toEqual([]);
    expect(said()).toEqual(["R1 is locked and stays where it is."]);
    await click(renderer, R10, { ctrlKey: true });
    await suggest();
    expect(asked(fake)).toEqual([[ITEMS.r10]]);
    expect(said()).toEqual(["1 component placed.", "R1 is locked and stays where it is."]);
  });

  it("are one step, which the note takes back", async () => {
    await openBoard(waiting(2));
    const before = shownBoard();
    await suggest();
    await submit("Undo");
    await settle();
    expect(shownBoard()).toEqual(before);
    expect(note()).toBeNull();
  });

  it("can no longer be taken back from the note once something else has changed", async () => {
    const { fake } = await openBoard();
    await suggest();
    await changeAs(fake, "agent", [{ type: "rename_project", name: "Lamp" }]);
    expect(note()).toBeNull();
  });

  it("offer no undo when an agent was quicker with a change of its own", async () => {
    const { fake } = await openBoard();
    fake.on("change_arrange", () => {
      const arranged = fake.arrange("user", ITEMS.board, null);
      fake.change("agent", [{ type: "rename_project", name: "Lamp" }]);
      return arranged;
    });
    await suggest();
    expect(said()).toEqual(["1 component placed."]);
    expect(within(note()!).queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("keep only their own buttons busy", async () => {
    const { fake } = await openBoard();
    const release = holdBack(fake, "change_arrange", () => fake.arrange("user", ITEMS.board, null));
    await suggest();
    expect(tool()).toMatchObject({ disabled: true, textContent: "Placing…" });
    expect(besideTheList()).toMatchObject({ disabled: true, textContent: "Placing…" });
    press("Track");
    expect(screen.getByRole("button", { name: "Track" }).getAttribute("aria-pressed")).toBe("true");
    await release();
    await settle();
    expect(said()).toEqual(["1 component placed."]);
    expect(tool().textContent).toBe("Suggest places");
  });

  it("are refused over the board", async () => {
    const { fake } = await openBoard();
    fake.refuse("change_arrange", { code: "INTERNAL", message: "no place was found" });
    await suggest();
    expect(screen.getByText("No place was found.")).toBeDefined();
    expect(tool().disabled).toBe(false);
  });

  it("are read and put away", async () => {
    await openBoard();
    await suggest();
    press("Close");
    expect(note()).toBeNull();
  });

  it("cannot be asked for while the router works", async () => {
    const { fake } = await openBoard();
    fake.router.start("agent", ITEMS.board);
    act(() => fake.router.finishRound());
    await settle();
    expect(tool().disabled).toBe(true);
    expect(besideTheList().disabled).toBe(true);
  });
});
