import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, choose, onlyElectronics, startWithFlatView } from "../../test/support/app";
import { piecesOf } from "../../test/support/boardPage";
import { BOARD, captionsOf, CIRCUIT, electronics, ITEMS } from "../../test/support/electronics";
import { sceneOf } from "../../test/support/fakeFlatRenderer";
import { click, lendRenderer } from "../../test/support/flat";
import { holdBack, submit, tick, turnTo } from "../../test/support/form";
import { changeAs, settle, settleBoard } from "../../test/support/open";
import { chosen, HOLES, OPEN, openTab, outline, problem, row, spoil, tab, TOUCHING } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import type { BoardView, CheckedItem, Command, Problem } from "../shared/contract";

const HINT = "Updating copper areas and checks…";
const NOTHING_WRONG = "Nothing needs your attention here.";
const [R1, R10] = [ITEMS.r1, ITEMS.r10];

const AT_R10 = problem({
  rule: "pin_not_connected",
  title: "Pin not connected",
  items: [`pin:${R10}:2`],
  text: "pin 2 of R10 (passive) is not connected",
  page: ITEMS.powerPage,
  at: [50, 56.19],
});

const ADD_VIA: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [
    {
      type: "lay",
      tracks: [],
      vias: [{ id: ITEMS.missing, net: "LED", at: [13, 14], diameter: 0.6, hole: 0.3, from: "F.Cu", to: "B.Cu", rings: "all" }],
    },
  ],
};

const view = () => screen.getByRole("application").getAttribute("aria-label");

/** Opens a circuit with these problems in its list. */
async function openCircuit(problems: Problem[]) {
  const { fake, renderer } = await startWithFlatView(onlyElectronics());
  await spoil(fake, CIRCUIT, problems);
  await openTab("Problems");
  return { fake, renderer };
}

/** Opens the board with these problems, but leaves its details open. */
async function openBoard(problems: Problem[]) {
  const { fake } = await startWithFlatView(onlyElectronics());
  const renderer = lendRenderer();
  await spoil(fake, BOARD, problems);
  await turnTo("Boards");
  await settle();
  return { fake, renderer };
}

const shownOn = (fake: FakeBackend) =>
  (fake.calls.filter(({ command }) => command === "flat_scene_changes").at(-1)?.args.request as { view: BoardView }).view;

describe("T-CIRCUITUI-03 a problem in the list of a circuit", () => {
  it("T-CIRCUITUI-03 opens its page and shows the place", async () => {
    const { renderer } = await openCircuit([AT_R10, OPEN]);
    expect(view()).toBe("Page Main");
    expect(outline()[2]).toBe("Pin 2 of R10 (passive) is not connected. | Power");
    await submit(/^Pin 2 of R10/);
    expect(view()).toBe("Page Power");
    expect(renderer.sight).toEqual({ at: [50, 56.19], reach: 15 });
    expect(renderer.last("setHighlight")?.[1]).toEqual([`pin:${R10}:2`]);
    expect(chosen()).toEqual(["Pin 2 of R10 (passive) is not connected."]);
  });

  it("T-CIRCUITUI-03 selects of several items those that are on its page", async () => {
    const items = [`unit:${R1}:1`, `unit:${R10}:1`];
    const { renderer } = await openCircuit([problem({ items, text: "two are alike", page: ITEMS.mainPage, at: [100, 100] })]);
    await submit(/^Two are alike/);
    expect(renderer.last("setHighlight")?.[1]).toEqual([`unit:${R1}:1`, ...captionsOf(`${R1}:1`)]);
    expect(renderer.sight).toEqual({ at: [100, 100], reach: 15 });
  });

  it("T-CIRCUITUI-03 only says where a problem without a page belongs", async () => {
    const { renderer } = await openCircuit([problem({ items: [`unit:${R1}:2`], text: "unit 2 of R1 stands on no page" })]);
    await click(renderer, `unit:${R1}:1`);
    const before = renderer.sight;
    expect(outline()[2]).toBe("Unit 2 of R1 stands on no page. | On no page");
    await submit(/^Unit 2 of R1/);
    expect([view(), renderer.sight]).toEqual(["Page Main", before]);
    expect(renderer.last("setHighlight")?.[1]).toEqual([]);
    expect(chosen()).toEqual(["Unit 2 of R1 stands on no page."]);
  });

  it("T-CIRCUITUI-03 stays marked until something else is selected", async () => {
    const { renderer } = await openCircuit([AT_R10]);
    await submit(/^Pin 2 of R10/);
    await click(renderer, undefined);
    expect(chosen()).toEqual([]);
  });
});

describe("T-BOARDUI-05 a problem in the list of a board", () => {
  const COURTYARDS = problem({
    rule: "courtyards_overlap",
    title: "Components overlap",
    items: [`component:${R1}`, `loose:${ITEMS.hole}`],
    text: "R1 and H1 overlap",
    layer: "B.CrtYd",
    at: [8, 15],
  });

  it("T-BOARDUI-05 shows its place, with the layer it is on even when that was hidden", async () => {
    const { fake, renderer } = await openBoard([COURTYARDS]);
    expect(shownOn(fake)).toEqual({
      layers: ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS", "Edge.Cuts"],
      top: "F.Cu",
      open_connections: true,
    });
    await openTab("Problems");
    expect(outline()[2]).toBe("R1 and H1 overlap. | Back courtyard · B.CrtYd");
    await submit(/^R1 and H1 overlap/);
    expect(shownOn(fake)).toEqual({
      layers: ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS", "B.CrtYd", "Edge.Cuts"],
      top: "B.CrtYd",
      open_connections: true,
    });
    expect(renderer.sight).toEqual({ at: [8, 15], reach: 5 });
    // Both are marked with their pads and texts.
    const hole = `loose:${ITEMS.hole}`;
    const pieces = [...piecesOf(`component:${R1}`), hole, `pad:${hole}:0`, ...captionsOf(hole)];
    expect(renderer.last("setHighlight")?.[1]).toEqual(pieces);
    expect(chosen()).toEqual(["R1 and H1 overlap."]);
  });

  it("T-BOARDUI-05 switches the lines of open connections on when it is one of them", async () => {
    const pads = [`pad:component:${R1}:0`, `pad:loose:${ITEMS.hole}:0`];
    const { fake, renderer } = await openBoard([{ ...OPEN, items: pads, at: [12.7, 24.6] }]);
    tick("Open connections");
    await settle();
    const before = shownOn(fake);
    expect(before.open_connections).toBe(false);
    await openTab("Problems");
    await submit(/^R1 still has to be connected/);
    expect(shownOn(fake)).toEqual({ ...before, open_connections: true });
    expect(renderer.sight).toEqual({ at: [12.7, 24.6], reach: 5 });
    expect(renderer.last("setHighlight")?.[1]).toEqual(pads);
  });
});

describe("T-SESSION-25 a change to a board", () => {
  it("T-SESSION-25 is in the window before its areas and its check are done", async () => {
    const { fake, renderer } = await openBoard([]);
    await openTab("Problems");
    fake.settlingTime = null;
    fake.flatScenes.set(ITEMS.board, sceneOf({ copper: "2" }));
    await changeAs(fake, "agent", [ADD_VIA]);
    expect(renderer.marks()).toEqual({ copper: "2" });
    expect(screen.getAllByText(HINT)).toHaveLength(2);
    expect(screen.queryByRole("button", { name: / in Blinker board$/ })).toBeNull();

    fake.flatScenes.set(ITEMS.board, sceneOf({ copper: "2", areas: "1" }));
    fake.problems.set(ITEMS.board, [TOUCHING]);
    await settleBoard(fake, ITEMS.board);
    expect(renderer.marks()).toEqual({ copper: "2", areas: "1" });
    expect(screen.queryByText(HINT)).toBeNull();
    expect(screen.getByRole("button", { name: "1 error in Blinker board" })).toBeDefined();
    expect(outline()).toEqual(["Errors (1)", "Copper too close 1", "The track of LED touches R1. | Front copper · F.Cu"]);
  });

  it("T-SESSION-25 leaves open whether something is wrong with a board that was not checked yet", async () => {
    const { fake } = await openCircuit([]);
    fake.settlingTime = null;
    await changeAs(fake, "agent", [ADD_VIA]);
    await turnTo("Boards");
    expect([screen.getByText(HINT).textContent, screen.queryByText(NOTHING_WRONG)]).toEqual([HINT, null]);
    await settleBoard(fake, ITEMS.board);
    expect([screen.queryByText(HINT), screen.getByText(NOTHING_WRONG).textContent]).toEqual([null, NOTHING_WRONG]);
  });

  it("T-SESSION-25 has nothing to wait for in a circuit", async () => {
    const { fake } = await openCircuit([]);
    fake.settlingTime = null;
    await changeAs(fake, "agent", [{ type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" }]);
    expect(screen.queryByText(HINT)).toBeNull();
  });
});

describe("the way to the list", () => {
  it.each<["Circuits" | "Boards", string, CheckedItem, string]>([
    ["Circuits", "Blinker", CIRCUIT, "Page Main"],
    ["Boards", "Blinker board", BOARD, "Board Blinker board"],
  ])("T-PANEL-07 leads from the tab %s and the mark of %s in the tree to its list", async (mode, name, item, title) => {
    const { fake } = await startWithFlatView((project) => Object.assign(project, electronics()));
    await spoil(fake, item, [TOUCHING]);
    expect(screen.queryByRole("button", { name: `1 error in ${name}` })).toBeNull();
    expect(screen.getByRole("button", { name: `${mode}, 1 error` }).textContent).toBe(`${mode}1`);
    await turnTo(mode);
    await submit(`1 error in ${name}`);
    await settle();
    expect(view()).toBe(title);
    expect(outline().slice(0, 2)).toEqual(["Errors (1)", "Copper too close 1"]);
  });

  it("keeps what is selected when the document of the mark is open already", async () => {
    const { fake, renderer } = await startWithFlatView(onlyElectronics());
    await spoil(fake, CIRCUIT, [TOUCHING]);
    await click(renderer, `unit:${R1}:1`);
    await submit("1 error in Blinker");
    expect(tab("Problems").getAttribute("aria-selected")).toBe("true");
    expect(renderer.last("setHighlight")?.[1]).toEqual([`unit:${R1}:1`, ...captionsOf(`${R1}:1`)]);
  });

  it("stays open from document to document, and starts anew with the next project", async () => {
    const isListOpen = () => tab("Problems").getAttribute("aria-selected") === "true";
    await openCircuit([]);
    await turnTo("Boards");
    expect(isListOpen()).toBe(true);
    await openTab("Details");
    await turnTo("Circuits");
    expect(isListOpen()).toBe(false);
    await openTab("Problems");
    await choose("Close project");
    await answer("Discard");
    fireEvent.click(screen.getByText("C:\\Projects\\Bracket"));
    await settle();
    await settle();
    expect(isListOpen()).toBe(false);
  });

  it("drops a list that comes when another document is open already", async () => {
    const { fake } = await openCircuit([TOUCHING]);
    await spoil(fake, BOARD, [HOLES]);
    await openTab("Details");
    const letThrough = holdBack(fake, "query_problems", ({ item }) => ({
      is_settled: true,
      problems: fake.problems.get((item as CheckedItem).id),
    }));
    await openTab("Problems");
    await turnTo("Boards");
    await letThrough();
    expect(outline()).toEqual([]);
    await letThrough();
    expect(outline()).toEqual(["Warnings (1)", "Holes too close 1", "The holes of two vias are too close."]);
  });

  it("lets Escape close a note without touching what is selected", async () => {
    const { renderer } = await openCircuit([AT_R10]);
    await submit(/^Pin 2 of R10/);
    await submit("Accept…");
    fireEvent.keyDown(screen.getByLabelText("Note"), { key: "Escape" });
    await settle();
    expect(document.activeElement).toBe(row("Pin 2 of R10"));
    expect(renderer.last("setHighlight")?.[1]).toEqual([`pin:${R10}:2`]);
    fireEvent.keyDown(row("Pin 2 of R10"), { key: "Escape" });
    await settle();
    expect(renderer.last("setHighlight")?.[1]).toEqual([]);
  });
});
