import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import {
  AT_HOLE,
  AT_R1,
  guides,
  HOLE,
  motion,
  openBoard,
  piecesBeside,
  piecesOf,
  place,
  R1,
  R10,
  sentBoardEdits,
  sentBoardLabels,
  sentMoves,
  shownBoard,
  shownView,
  TITLE,
  TRACK,
  VIA,
} from "../../../test/support/boardPage";
import { BOARD, captionsOf, ITEMS } from "../../../test/support/electronics";
import { click, facts, fields, picture } from "../../../test/support/flat";
import { fill, holdBack, press, submit } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";
import { changeAs, settle } from "../../../test/support/open";
import type { Project } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { itemSelection } from "../../shared/state/itemSelection";
import { undo } from "../../shared/state/session";
import { copperOn } from "./model/areas";

const selected = () => itemSelection.get().selected;
const r1 = () => shownBoard().placements.find(({ component }) => component === ITEMS.r1);
const note = () => screen.queryByRole("alert")?.textContent;

describe("T-BOARDUI-01: moving with the pointer", () => {
  it("lifts a component with its pads and texts, takes it along on the grid, and is one change with one undo step", async () => {
    const { fake, renderer, mouse } = await openBoard();
    mouse.press(AT_R1, R1);
    mouse.pull([12.33, 20.02]);
    await settle();
    expect(renderer.preview).toEqual(piecesOf(R1));
    expect(renderer.last("placePreview")).toEqual([2.3, 0, 0, false, ...AT_R1]);
    mouse.pull([12.33, 21.48]);
    expect(renderer.last("placePreview")).toEqual([2.3, 1.5, 0, false, ...AT_R1]);
    expect(renderer.count("lift")).toBe(1);
    expect(sentMoves(fake)).toEqual([]);

    await mouse.release([12.33, 21.48]);
    expect(sentMoves(fake)).toEqual([{ board: ITEMS.board, items: [R1], motion: motion([2.3, 1.5]), label: "Move" }]);
    expect(selected()).toEqual([R1]);
    expect(r1()?.at).toEqual([12.3, 21.5]);
    await act(undo);
    expect(r1()?.at).toEqual(AT_R1);
  });

  it("picks a component up between its pads, where nothing is drawn, and marks it with them", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.click(AT_R1);
    expect(selected()).toEqual([R1]);
    expect(renderer.last("setHighlight")).toEqual([R1, piecesOf(R1)]);
    mouse.press(AT_R1);
    mouse.pull([12, 20]);
    await settle();
    await mouse.release([12, 20]);
    expect(sentMoves(fake)).toMatchObject([{ items: [R1], motion: motion([2, 0]) }]);
    await mouse.click([10, 21]);
    expect(selected()).toEqual([]);
  });

  it("lets the lines to its connections follow, and leaves all others out of the picture meanwhile", async () => {
    const { fake, renderer, mouse } = await openBoard(place(ITEMS.r10, 30, 20));
    expect(shownView(fake).open_connections).toBe(true);
    mouse.press(AT_R1, R1);
    mouse.pull([12, 20]);
    await settle();
    expect(shownView(fake).open_connections).toBe(false);
    expect(guides(renderer)).toEqual([[[11.2, 20], [29.2, 20]]]);
    await key("r");
    expect(guides(renderer)).toEqual([[[12, 19.2], [29.2, 20]]]);
    await mouse.release([12, 20]);
    await settle();
    expect(guides(renderer)).toEqual([]);
    expect(shownView(fake).open_connections).toBe(true);
  });

  it("draws no such lines when the user does not want to see any", async () => {
    const { renderer, mouse } = await openBoard(place(ITEMS.r10, 30, 20));
    fireEvent.click(screen.getByLabelText("Open connections"));
    mouse.press(AT_R1, R1);
    mouse.pull([12, 20]);
    await settle();
    expect(guides(renderer)).toEqual([]);
  });

  it("takes along what is selected, at any of its pads, and turns and flips all of it around the middle", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await click(renderer, HOLE);
    await click(renderer, TITLE, { shiftKey: true });
    await click(renderer, R1, { shiftKey: true });
    mouse.press(AT_R1, `pad:${R1}:1`);
    mouse.pull([11, 20]);
    await key("r");
    await key("f");
    await mouse.release([11, 20]);
    // Between the hole at (3, 4) and the title at (25, 28).
    const around: [number, number] = [14, 16];
    // The renderer mirrors first and turns then, the project the other way around.
    expect(renderer.last("placePreview")).toEqual([1, 0, 270, true, ...around]);
    expect(sentMoves(fake)).toEqual([
      {
        board: ITEMS.board,
        items: [R1, HOLE, TITLE],
        motion: motion([1, 0], { around, turn: 90, flipped: true }),
        label: "Move",
      },
    ]);
  });

  it("works without holding the button after M, until a click drops it", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.click(AT_R1, R1);
    await key("m");
    mouse.move([20, 22]);
    expect(renderer.last("placePreview")).toEqual([10, 2, 0, false, ...AT_R1]);
    expect(picture().textContent).toContain("Click where it goes. R turns it, F flips it.");
    await mouse.click([20.04, 22]);
    expect(sentMoves(fake).map(({ motion }) => motion)).toEqual([motion([10, 2])]);
    expect(renderer.preview).toBeUndefined();
  });

  it("goes on when the app is slow to say where things lie, even when it was dropped already", async () => {
    const { fake, renderer, mouse } = await openBoard();
    const answer = holdBack(fake, "query_lifted", () => ({ at: AT_R1, middle: AT_R1, lines: [] }));
    await mouse.drag(AT_R1, [12, 20], R1);
    await key("r");
    expect([renderer.preview, sentMoves(fake)]).toEqual([undefined, []]);
    await answer();
    expect(sentMoves(fake).map(({ motion }) => motion)).toEqual([motion([2, 0], { turn: 90 })]);
  });

  it("puts everything back at Escape, whether it is in the hand already or not", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.click(AT_R1, R1);
    await key("m");
    await key("Escape");
    expect(renderer.preview).toBeUndefined();
    const answer = holdBack(fake, "query_lifted", () => ({ at: AT_R1, middle: AT_R1, lines: [] }));
    await key("m");
    await key("Escape");
    await answer();
    expect([renderer.preview, selected()]).toEqual([undefined, [R1]]);
    expect(sentMoves(fake)).toEqual([]);
  });

  it("goes step by step with the arrow keys, in the grid that is chosen", async () => {
    const { fake, mouse } = await openBoard();
    await mouse.click(AT_R1, R1);
    await key("ArrowRight");
    fill("Grid", "1.27 mm");
    await key("ArrowDown");
    expect(sentMoves(fake).map(({ motion }) => motion.by)).toEqual([[0.1, 0], [0, -1.27]]);
  });

  it("pulls up a rectangle where a drag begins on a track, which cannot be moved", async () => {
    const { fake, mouse } = await openBoard();
    await mouse.drag([2, 2], [30, 25], TRACK);
    expect(sentMoves(fake)).toEqual([]);
    expect(selected()).toEqual([R1, HOLE, TRACK, VIA]);
  });
});

describe("T-BOARDUI-08: a board that is covered with copper", () => {
  const COPPER = `area:${ITEMS.area}`;
  const [REFERENCE = ""] = captionsOf(R1);
  /** Between the letters of R1, which stand 1.5 mm above it. */
  const BETWEEN: Vec2 = [10, 21.5];
  const covered = ({ boards }: Project) => {
    const outline: Vec2[] = [[0, 0], [50, 0], [50, 30], [0, 30]];
    boards[0]?.areas.push({ id: ITEMS.area, name: "", layers: ["B.Cu"], outline, cutouts: [], kind: copperOn("GND") });
  };

  it.each<[string, Vec2, string]>([
    ["a text between its letters", BETWEEN, REFERENCE],
    ["a component between its pads", AT_R1, R1],
  ])("T-BOARDUI-08 lets %s be marked, taken along and turned", async (_, at, meant) => {
    const { fake, renderer, mouse } = await openBoard(covered);
    mouse.move(at, COPPER);
    expect(renderer.last("setHighlight")).toEqual([meant, []]);
    await mouse.drag(at, [at[0] + 2, at[1]], COPPER);
    expect(selected()).toEqual([meant]);
    mouse.move([at[0] + 2, at[1]], COPPER);
    await key("r");
    expect(sentMoves(fake)).toMatchObject([
      { items: [meant], motion: { by: [2, 0], turn: 0 }, label: "Move" },
      { items: [meant], motion: { by: [0, 0], turn: 90 }, label: "Turn" },
    ]);
  });

  it("T-BOARDUI-08 leaves everything else to the area, where a drag pulls up a rectangle", async () => {
    const { fake, mouse } = await openBoard(covered);
    await mouse.click([15, 25], COPPER);
    expect(selected()).toEqual([COPPER]);
    itemSelection.set({ selected: [] });
    await mouse.drag([15, 25], [1, 1], COPPER);
    expect(sentMoves(fake)).toEqual([]);
    expect(selected()).toEqual(expect.arrayContaining([R1, HOLE, TRACK]));
  });
});

describe("T-BOARDUI-01: turning, flipping and locking", () => {
  it.each([
    ["r", { turn: 90, flipped: false }, "Turn", { angle: 90, side: "front" }],
    ["f", { turn: 0, flipped: true }, "Flip", { angle: 180, side: "back" }],
  ] as const)("changes a component where it stands with %s", async (name, done, label, expected) => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.click(AT_R1, R1);
    await key(name);
    expect(sentMoves(fake)).toEqual([{ board: ITEMS.board, items: [R1], motion: motion([0, 0], done), label }]);
    expect(r1()).toMatchObject({ at: AT_R1, ...expected });
    expect(renderer.count("fit")).toBe(0);
  });

  it("does it with several around the point of the grid next to their middle", async () => {
    const { fake, renderer } = await openBoard(place(ITEMS.r1, 10.1, 20));
    await click(renderer, HOLE);
    await click(renderer, R1, { shiftKey: true });
    await submit("Turn");
    // Their middle is at (6.55, 12).
    expect(sentMoves(fake).map(({ items, motion }) => [items, motion.around])).toEqual([[[HOLE, R1], [6.6, 12]]]);
  });

  it("fits the board in the window with F as long as nothing is selected, and with Home at any time", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await key("f");
    expect(renderer.count("fit")).toBe(1);
    await mouse.click(AT_R1, R1);
    await key("Home");
    expect(renderer.count("fit")).toBe(2);
    expect(sentMoves(fake)).toEqual([]);
  });

  it("locks what is selected, and unlocks it when all of it is locked", async () => {
    const { fake, renderer } = await openBoard();
    await click(renderer, `pad:${R1}:0`);
    await click(renderer, HOLE, { shiftKey: true });
    await key("l");
    const isLocked = () => [r1()?.locked, shownBoard().loose[0]?.locked];
    expect(isLocked()).toEqual([true, true]);
    await submit("Unlock");
    expect(isLocked()).toEqual([false, false]);
    expect(sentBoardLabels(fake)).toEqual(["Lock", "Unlock"]);
  });

  it("only locks those that are not yet, and offers it for nothing else", async () => {
    const { fake, renderer } = await openBoard(place(ITEMS.r1, ...AT_R1, { locked: true }));
    const lock = () => screen.getByRole<HTMLButtonElement>("button", { name: /^(Un)?lock$/i });
    await click(renderer, TITLE);
    expect(lock().disabled).toBe(true);
    await click(renderer, R10);
    expect(lock().disabled).toBe(true);
    await click(renderer, R1);
    expect(lock().textContent).toBe("Unlock");
    await click(renderer, HOLE, { shiftKey: true });
    expect(lock().textContent).toBe("Lock");
    await key("l");
    expect(sentBoardEdits(fake)[0]?.map(({ type }) => type)).toEqual(["draw"]);
  });

  it.each(["drag", "m", "r", "f"])("says which one is locked when it should move by %s, and leaves it", async (way) => {
    const { fake, renderer, mouse } = await openBoard(place(ITEMS.r1, ...AT_R1, { locked: true }));
    if (way === "drag") await mouse.drag(AT_R1, [20, 20], R1);
    else {
      await click(renderer, HOLE);
      await click(renderer, R1, { shiftKey: true });
      await key(way);
    }
    expect(note()).toBe("R1 is locked.");
    expect([renderer.preview, sentMoves(fake)]).toEqual([undefined, []]);
    await mouse.click([45, 5]);
    await mouse.drag(AT_HOLE, [5, 5], HOLE);
    expect(note()).toBeUndefined();
  });
});

describe("the key U", () => {
  it("grows the selection to all copper that hangs together, and means nothing without any", async () => {
    const { renderer } = await openBoard(({ boards }) =>
      boards[0]?.tracks.push({ id: ITEMS.missing, net: "LED", layer: "F.Cu", width: 0.25, from: [13, 14], to: [20, 14] }),
    );
    await click(renderer, R1);
    await key("u");
    expect(selected()).toEqual([R1]);
    await click(renderer, TRACK, { shiftKey: true });
    await key("u");
    expect(selected()).toEqual([R1, TRACK, `track:${ITEMS.missing}`]);
  });
});

describe("T-BOARDUI-01: components beside the board", () => {
  it.each(["Place", "t", "m", "drag"])("get a place with %s", async (way) => {
    const { fake, renderer, mouse } = await openBoard();
    // Where the stand-in puts the first one beside the board.
    const beside: [number, number] = [55, 30];
    if (way === "drag") await mouse.drag(beside, [20, 15], R10);
    else {
      if (way === "Place") await submit("Place R10");
      else {
        await submit("R10 1k");
        await key(way);
      }
      mouse.move([18, 15]);
      expect(renderer.preview).toEqual(piecesBeside(R10));
      await mouse.click([20, 15]);
    }
    expect(sentMoves(fake)).toEqual([
      { board: ITEMS.board, items: [R10], motion: motion([-35, -15], { around: beside }), label: "Move" },
    ]);
    expect(shownBoard().placements[1]).toMatchObject({ component: ITEMS.r10, at: [20, 15], side: "front" });
    expect(fields().slice(0, 2)).toEqual([["X", "20"], ["Y", "15"]]);
  });

  it("stand first in the list, with their number and what keeps them from getting a place", async () => {
    await openBoard();
    const headings = screen.getAllByRole("heading", { level: 3 }).map(({ textContent }) => textContent);
    expect(headings).toEqual(["Not placed yet (2)", "On the board (2)"]);
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "Place R2" });
    expect([button.disabled, button.title]).toEqual([true, "It has no footprint yet. Choose one in the circuit."]);
  });
});

describe("T-BOARDUI-01: removing", () => {
  it("takes components off the board, and deletes the rest in the same change", async () => {
    const { fake, renderer } = await openBoard();
    for (const item of [TRACK, VIA, TITLE, HOLE, `pad:${R1}:0`]) await click(renderer, item, { shiftKey: true });
    await key("Delete");
    expect(sentBoardEdits(fake)).toEqual([
      [
        { type: "take_off", components: [ITEMS.r1] },
        {
          type: "delete",
          tracks: [ITEMS.track],
          vias: [ITEMS.via],
          areas: [],
          texts: [ITEMS.title],
          drawings: [],
          loose: [ITEMS.hole],
        },
      ],
    ]);
    expect(sentBoardLabels(fake)).toEqual(["Delete"]);
  });

  it("says so when it only takes components off, which stay in the circuit", async () => {
    const { fake, renderer } = await openBoard();
    await click(renderer, R1);
    await submit("Delete");
    expect(sentBoardEdits(fake)).toEqual([[{ type: "take_off", components: [ITEMS.r1] }]]);
    expect(sentBoardLabels(fake)).toEqual(["Take off the board"]);
    expect(facts()).toContainEqual(["Status", "No place yet"]);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Delete" }).disabled).toBe(true);
  });

  it("tells why it is refused", async () => {
    const { renderer } = await openBoard(place(ITEMS.r1, ...AT_R1, { locked: true }));
    await click(renderer, R1);
    await key("Delete");
    expect(note()).toBe("R1 is locked.");
    expect(shownBoard().placements).toHaveLength(1);
  });
});

describe("T-BOARDUI-01: an agent in the middle", () => {
  it("deletes what is being moved", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.click(AT_HOLE, HOLE);
    await key("m");
    const gone = { tracks: [], vias: [], areas: [], texts: [], drawings: [], loose: [ITEMS.hole] };
    await changeAs(fake, "agent", [{ type: "edit_board", board: ITEMS.board, edits: [{ type: "delete", ...gone }] }]);
    expect([renderer.preview, note()]).toEqual([undefined, "What you were moving was deleted meanwhile."]);
    await mouse.click([20, 20]);
    expect(sentMoves(fake)).toEqual([]);
  });

  it("deletes the whole board", async () => {
    const { fake, mouse } = await openBoard();
    const answer = holdBack(fake, "query_lifted", () => ({ at: AT_R1, middle: AT_R1, lines: [] }));
    mouse.press(AT_R1, R1);
    mouse.pull([12, 20]);
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    await answer();
    expect(screen.queryByLabelText("Board Blinker board")).toBeNull();
    expect(sentMoves(fake)).toEqual([]);
    await act(undo);
    act(() => itemSelection.set({ selected: [] }));
    expect(fake.project.boards[0]?.id).toBe(BOARD.id);
  });
});

describe("the layer on top", () => {
  const top = () => screen.getByLabelText<HTMLSelectElement>("Layer").selectedOptions[0]?.text;

  it("changes by key, in the picture and beside it", async () => {
    const { fake } = await openBoard(({ boards }) => Object.assign(boards[0] ?? {}, { copper_layers: 4 }));
    expect(top()).toBe("Front copper");
    await key("+");
    expect(top()).toBe("Inner copper 1");
    await key("PageDown");
    expect([top(), shownView(fake).top]).toEqual(["Back copper", "B.Cu"]);
    await key("+");
    expect(top()).toBe("Front copper");
    await key("-");
    expect(top()).toBe("Back copper");
    await key("PageUp");
    expect(top()).toBe("Front copper");
    fill("Layer", "Inner copper 2");
    expect(top()).toBe("Inner copper 2");
  });

  it("does not zoom with the same keys", async () => {
    const { renderer } = await openBoard();
    await key("+");
    await key("-");
    expect(renderer.count("zoom")).toBe(0);
  });
});

describe("the grid of a board", () => {
  it("is a tenth of a millimetre at first, and can have any distance", async () => {
    const { renderer } = await openBoard();
    expect(renderer.last("setGrid")).toEqual([0.1]);
    fill("Grid", "Other…");
    const distance = screen.getByLabelText("Distance");
    fireEvent.change(distance, { target: { value: "0" } });
    expect(screen.getByRole("alert").textContent).toBe("From 0.001 to 100 mm.");
    fireEvent.change(distance, { target: { value: "50 mil" } });
    press("Use this grid");
    expect(renderer.last("setGrid")).toEqual([1.27]);
    fill("Grid", "Other…");
    fireEvent.change(screen.getByLabelText("Distance"), { target: { value: "0.3" } });
    press("Use this grid");
    expect(renderer.last("setGrid")).toEqual([0.3]);
    expect(screen.getByLabelText<HTMLSelectElement>("Grid").selectedOptions[0]?.text).toBe("0.3 mm");
  });
});
