import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { AT_R1, didOnBoard, HOLE, openBoard, place, R1, R10, shownBoard, TRACK } from "../../../../test/support/boardPage";
import { captionsOf, ITEMS, text } from "../../../../test/support/electronics";
import type { FakeFlatRenderer } from "../../../../test/support/fakeFlatRenderer";
import { click } from "../../../../test/support/flat";
import { fill, press, submit, tick } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { BoardTool } from "../../../shared/contract";
import { itemSelection } from "../../../shared/state/itemSelection";
import { session } from "../../../shared/state/session";

const BESIDE_R1 = place(ITEMS.r10, 30, 10);
const ALL = [R1, R10, HOLE];

const button = () =>
  within(screen.getByRole("toolbar", { name: "Board" })).getByRole<HTMLButtonElement>("button", { name: "Arrange" });
const form = () => within(screen.getByRole("form"));
const submitter = () => form().getByRole<HTMLButtonElement>("button", { name: "Arrange" });
const note = () => screen.queryByRole("region", { name: "What was done" });
const said = () => [...(note()?.querySelectorAll("[role=status] p") ?? [])].map(({ textContent }) => textContent);
const selected = () => itemSelection.get().selected;
const lastStep = () => session.get().snapshot?.undo?.label;

const asked = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "tool_use_on_board").map(({ args }) => args.tool as BoardTool);

async function select(renderer: FakeFlatRenderer, items: string[]): Promise<void> {
  for (const [index, item] of items.entries()) await click(renderer, item, { ctrlKey: index > 0 });
}

/** Opens the menu and chooses the entry that begins like this. */
async function choose(name: string): Promise<void> {
  fireEvent.click(button());
  fireEvent.click(screen.getByRole("menuitem", { name: new RegExp(`^${name}`) }));
  await settle();
  await settle();
}

async function arrange(): Promise<void> {
  fireEvent.click(submitter());
  await settle();
  await settle();
}

describe("T-BOARDUI-41 the menu Arrange", () => {
  it.each<[string, BoardTool]>([
    ["Align left edges", { type: "align", components: ALL, to: "left" }],
    ["Align right edges", { type: "align", components: ALL, to: "right" }],
    ["Align top edges", { type: "align", components: ALL, to: "top" }],
    ["Align bottom edges", { type: "align", components: ALL, to: "bottom" }],
    ["Align middles above each other", { type: "align", components: ALL, to: "column" }],
    ["Align middles side by side", { type: "align", components: ALL, to: "row" }],
    ["Spread evenly across", { type: "spread", components: ALL, along: "x", gap: null }],
    ["Spread evenly down", { type: "spread", components: ALL, along: "y", gap: null }],
  ])("T-BOARDUI-41 does “%s” with one request", async (name, wish) => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, ALL);
    await choose(name);
    expect(asked(fake)).toEqual([wish]);
    expect(lastStep()).toBe(wish.type === "align" ? "Align components" : "Spread components");
    expect(note()).toBeNull();
    expect(selected()).toEqual(ALL);
  });

  it("T-BOARDUI-41 says how many components are needed", async () => {
    const { renderer } = await openBoard(BESIDE_R1);
    const lacks = () => {
      fireEvent.click(button());
      const items = screen.getAllByRole<HTMLButtonElement>("menuitem");
      const found = items.map((item) => (item.disabled ? item.querySelector("small")?.textContent : "ready"));
      fireEvent.keyDown(button(), { key: "Escape" });
      expect(screen.queryByRole("menu")).toBeNull();
      return found;
    };
    const [two, three] = ["needs 2 components", "needs 3 components"];
    const tooFew = (one: string) => [...Array<string>(6).fill(two), three, three, two, two, two, one, "ready"];
    expect(lacks()).toEqual(tooFew("needs 1 component"));
    await select(renderer, [HOLE]);
    expect(lacks()).toEqual(tooFew("needs 1 component"));
    await select(renderer, [R1, TRACK]);
    expect(lacks()).toEqual(tooFew("ready"));
    await select(renderer, [`pad:${R1}:0`, R10]);
    expect(lacks()).toEqual([...Array<string>(6).fill("ready"), three, three, ...Array<string>(5).fill("ready")]);
    await select(renderer, ALL);
    expect(lacks()).toEqual(Array<string>(13).fill("ready"));
  });

  it("T-BOARDUI-41 takes the components whose pads are selected", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [`pad:${R1}:0`, `pad:${R1}:1`, `pad:${R10}:0`]);
    await choose("Align left edges");
    expect(asked(fake)).toEqual([{ type: "align", components: [R1, R10], to: "left" }]);
  });

  it("T-BOARDUI-41 says over the board why something was refused", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [R1, R10]);
    fake.refuse("tool_use_on_board", { code: "BOARD_BUSY", message: "the router works on this board" });
    await choose("Align left edges");
    expect(screen.getByRole("alert").textContent).toBe("The router works on this board.");
    expect(note()).toBeNull();
  });
});

describe("T-BOARDUI-41 the forms for sizes", () => {
  it("T-BOARDUI-41 ask for a gap, and stay for another one", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [R1, R10]);
    await choose("Spread with a gap");
    expect(asked(fake)).toEqual([]);
    await arrange();
    fill("Direction", "Down");
    fill("Gap", "2");
    await arrange();
    const wish = { type: "spread", components: [R1, R10] };
    expect(asked(fake)).toEqual([{ ...wish, along: "x", gap: 0.5 }, { ...wish, along: "y", gap: 2 }]);
  });

  it("T-BOARDUI-41 set in a grid as close as they fit, unless distances are typed", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, ALL);
    await choose("Set in a grid");
    await arrange();
    fill("Columns", "3");
    fill("Across", "4");
    fill("Down", "5");
    await arrange();
    fill("Across", "");
    await arrange();
    const wish = { type: "grid", components: ALL, at: null };
    expect(asked(fake)).toEqual([
      { ...wish, columns: 2, across: null, down: null },
      { ...wish, columns: 3, across: 4, down: 5 },
      { ...wish, columns: 3, across: null, down: 5 },
    ]);
    fill("Down", "far");
    expect(submitter().disabled).toBe(true);
  });

  it("T-BOARDUI-41 set on a circle around their middle, unless a place is typed", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [R1, R10]);
    await choose("Set on a circle");
    await arrange();
    fill("Radius", "8");
    fill("Center X", "20");
    expect(submitter().disabled).toBe(true);
    expect(form().getByText("Type both, or none.")).toBeDefined();
    fill("Center Y", "15");
    fill("First at", "90");
    tick("Clockwise");
    tick("Turn with the circle");
    await arrange();
    const wish = { type: "circle", components: [R1, R10] };
    expect(asked(fake)).toEqual([
      { ...wish, center: null, radius: null, start: 0, clockwise: false, turn: true },
      { ...wish, center: [20, 15], radius: 8, start: 90, clockwise: true, turn: false },
    ]);
  });

  it("T-BOARDUI-41 work with what is selected by then", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, ALL);
    await choose("Set in a grid");
    expect(form().getByText("3 components selected.")).toBeDefined();
    await select(renderer, [R1]);
    expect(form().getByText("Select 2 components or more.")).toBeDefined();
    expect(submitter().disabled).toBe(true);
    await select(renderer, [R1, R10]);
    await arrange();
    expect(asked(fake)).toEqual([
      { type: "grid", components: [R1, R10], at: null, columns: 2, across: null, down: null },
    ]);
  });

  it("T-BOARDUI-41 say why something was refused, and stay", async () => {
    const { fake, renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [R1, R10]);
    await choose("Set in a grid");
    fake.refuse("tool_use_on_board", { code: "INVALID_ARGS", message: "too many columns" });
    await arrange();
    expect(form().getByRole("alert").textContent).toBe("Too many columns.");
    expect(submitter().disabled).toBe(false);
  });

  it.each<[string, () => void]>([
    ["Close", () => press("Close")],
    ["Escape", () => fireEvent.keyDown(screen.getByLabelText("Gap"), { key: "Escape" })],
    ["the router's panel", () => press("Route…")],
  ])("T-BOARDUI-41 go away with %s, and leave the selection alone", async (_, close) => {
    const { renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [R1, R10]);
    await choose("Spread with a gap");
    close();
    expect(screen.queryByRole("form", { name: "Spread with a gap" })).toBeNull();
    expect(selected()).toEqual([R1, R10]);
  });

  it("T-BOARDUI-41 make way for a tool, and come back after it", async () => {
    const { renderer } = await openBoard(BESIDE_R1);
    await select(renderer, [R1, R10]);
    await choose("Spread with a gap");
    const shown = () => screen.queryByRole("form", { name: "Spread with a gap" }) !== null;
    press("Track");
    expect(shown()).toBe(false);
    press("Select");
    expect(shown()).toBe(true);
  });
});

describe("T-BOARDUI-41 what there is to say afterwards", () => {
  it("T-BOARDUI-41 stays until it is closed, and leads to what was left out", async () => {
    const { fake, renderer } = await openBoard(place(ITEMS.r10, 30, 10, { locked: true }));
    await select(renderer, [R1, R10]);
    await choose("Align left edges");
    const places = shownBoard().placements.map(({ component, at }) => [component, at]);
    expect(Object.fromEntries(places)).toEqual({ [ITEMS.r1]: [30, AT_R1[1]], [ITEMS.r10]: [30, 10] });
    expect(said()).toEqual(["1 component moved."]);

    await changeAs(fake, "agent", [{ type: "rename_project", name: "Lamp" }]);
    await click(renderer, undefined);
    expect(selected()).toEqual([]);
    const list = within(screen.getByRole("group", { name: "Left out" }));
    fireEvent.click(list.getByRole("button", { name: "R10 is locked and stays where it is." }));
    await settle();
    expect(selected()).toEqual([R10]);
    expect(renderer.last("show")).toEqual([30, 10, 5, true]);

    press("Close");
    expect(note()).toBeNull();
  });

  it("T-BOARDUI-41 names those that lie on each other now, and shows both", async () => {
    const { renderer } = await openBoard(place(ITEMS.r10, 30, AT_R1[1]));
    await select(renderer, [R1, R10]);
    await choose("Align left edges");
    expect(within(screen.getByRole("group", { name: "Check these" })).getAllByRole("button")).toHaveLength(1);
    await submit("R1 and R10 overlap.");
    expect(selected()).toEqual([R1, R10]);
  });

  it("T-BOARDUI-41 is that nothing had to be done, and then there is no step", async () => {
    const { renderer } = await openBoard(place(ITEMS.r10, AT_R1[0], 10));
    await select(renderer, [R1, R10]);
    await choose("Align left edges");
    expect(said()).toEqual(["Nothing to do, they stand like that already."]);
    expect(lastStep()).toBeUndefined();
  });

  it("T-BOARDUI-41 makes way for the next wish", async () => {
    const { renderer } = await openBoard(place(ITEMS.r10, 30, 10, { locked: true }));
    await select(renderer, [R1, R10]);
    await choose("Align left edges");
    await select(renderer, [R1, HOLE]);
    await choose("Align top edges");
    expect(note()).toBeNull();
  });
});

describe("T-BOARDUI-46 names that cannot be read", () => {
  /** Both lie on their pads, and that of R10 has to stay there. */
  const ON_PADS = [
    place(ITEMS.r1, ...AT_R1, { reference_text: text(0, 0) }),
    place(ITEMS.r10, 30, 10, { reference_text: text(0, 0), locked: true }),
  ];
  const [NAME_OF_R10 = ""] = captionsOf(R10);
  const [NAME_OF_HOLE = ""] = captionsOf(HOLE);

  it("T-BOARDUI-46 all get free places in one step when nothing is selected", async () => {
    const { fake } = await openBoard(...ON_PADS);
    await choose("Move all names to free places");
    expect(asked(fake)).toEqual([{ type: "place_names", components: [] }]);
    expect(said()).toEqual(["1 name placed where it can be read.", "1 name can be read already."]);
    const names = shownBoard().placements.map(({ component, reference_text }) => [component, reference_text]);
    expect(Object.fromEntries(names)).toEqual({ [ITEMS.r1]: null, [ITEMS.r10]: text(0, 0) });
    expect(lastStep()).toBe("Place names");
    const list = within(screen.getByRole("group", { name: "Left out" }));
    expect(list.getAllByRole("button").map(({ textContent }) => textContent)).toEqual([
      "R10 is locked, so its reference stays hard to read.",
    ]);
  });

  it.each([
    ["components", [R1, HOLE]],
    ["a pad and a name", [`pad:${R1}:0`, NAME_OF_HOLE]],
  ])("T-BOARDUI-46 get free places only for what is selected: %s", async (_, items) => {
    const { fake, renderer } = await openBoard(...ON_PADS);
    await select(renderer, items);
    await choose("Move their names to free places");
    expect(asked(fake)).toEqual([{ type: "place_names", components: [R1, HOLE] }]);
    expect(selected()).toEqual(items);
  });

  it("T-BOARDUI-46 are listed when nothing is free for them, and lead to their component", async () => {
    const { fake, renderer } = await openBoard(...ON_PADS);
    const without = { items: [NAME_OF_R10], what: "the reference of R10", reason: "finds no free place" };
    fake.on("tool_use_on_board", () => didOnBoard({ left_out: [without] }));
    await choose("Move all names to free places");
    expect(said()).toEqual(["Nothing was moved."]);
    await submit("The reference of R10 finds no free place.");
    expect(selected()).toEqual([NAME_OF_R10]);
    expect(renderer.last("show")).toEqual([30, 10, 5, true]);
  });

  it("T-BOARDUI-46 stay when all can be read already, without a step", async () => {
    await openBoard(place(ITEMS.r10, 30, 10));
    await choose("Move all names to free places");
    expect(said()).toEqual(["3 names can be read already."]);
    expect(lastStep()).toBeUndefined();
  });
});
