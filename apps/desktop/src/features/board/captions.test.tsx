import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import {
  AT_HOLE,
  AT_R1,
  HOLE,
  motion,
  openBoard,
  place,
  R1,
  R10,
  sentBoardEdits,
  sentBoardLabels,
  sentMoves,
  shownBoard,
} from "../../../test/support/boardPage";
import { enter } from "../../../test/support/details";
import { captionsOf, ITEMS } from "../../../test/support/electronics";
import { click, facts, fields } from "../../../test/support/flat";
import { submit, tick } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import type { Vec2 } from "../../shared/geometry/vector";
import { itemSelection } from "../../shared/state/itemSelection";
import { undo } from "../../shared/state/session";

const [REFERENCE = "", VALUE = ""] = captionsOf(R1);
const [NAME_OF_HOLE = ""] = captionsOf(HOLE);
/** The footprints have it 1.5 mm above their middle. */
const above = ([x, y]: Vec2): Vec2 => [x, y + 1.5];

const selected = () => itemSelection.get().selected;
const note = () => screen.queryByRole("alert")?.textContent;
const r1 = () => shownBoard().placements.find(({ component }) => component === ITEMS.r1);
const hole = () => shownBoard().loose[0];
const shownBoxes = () => fields().filter(([label]) => String(label).startsWith("Show"));
const putBack = () => screen.getByRole<HTMLButtonElement>("button", { name: "Put back" });

describe("T-BOARDUI-07: the name and the value of a component on a board", () => {
  it.each([
    ["one that is free", false],
    ["one that is locked", true],
  ])("T-BOARDUI-07 follow the pointer without the component, as one change with one undo step, from %s", async (_, locked) => {
    const { fake, renderer, mouse } = await openBoard(place(ITEMS.r1, ...AT_R1, { locked }));
    const from = above(AT_R1);
    mouse.press(from, REFERENCE);
    mouse.pull([13, 22.5]);
    await settle();
    expect(renderer.preview).toEqual([REFERENCE]);
    await mouse.release([13, 22.5]);
    expect(sentMoves(fake)).toEqual([
      { board: ITEMS.board, items: [REFERENCE], motion: motion([3, 1], { around: from }), label: "Move" },
    ]);
    expect(selected()).toEqual([REFERENCE]);
    expect(r1()).toMatchObject({ at: AT_R1, locked, reference_text: { at: [3, 2.5], hidden: false }, value_text: null });
    await act(undo);
    expect(r1()).toMatchObject({ at: AT_R1, reference_text: null });
  });

  it("T-BOARDUI-07 are turned where they are, but change the side only with the component", async () => {
    const { fake, renderer } = await openBoard();
    await click(renderer, REFERENCE);
    await key("r");
    expect(sentMoves(fake)).toMatchObject([{ items: [REFERENCE], motion: motion([0, 0], { around: above(AT_R1), turn: 90 }) }]);
    expect(r1()).toMatchObject({ at: AT_R1, angle: 0, reference_text: { at: [0, 1.5], angle: 90 } });
    await key("f");
    expect(note()).toBe("The reference or value of a component changes its side only together with it.");
    expect(r1()).toMatchObject({ side: "front", reference_text: { angle: 90 } });
  });

  it("T-BOARDUI-07 are hidden by Delete in one edit, and the component shows them again, also a locked one", async () => {
    const { fake, renderer } = await openBoard(place(ITEMS.r1, ...AT_R1, { locked: true }));
    await click(renderer, REFERENCE);
    await click(renderer, VALUE, { shiftKey: true });
    await key("Delete");
    const both = { reference_text: { at: [0, 1.5], hidden: true }, value_text: { at: [0, -1.5], hidden: true } };
    expect(sentBoardEdits(fake)).toMatchObject([[{ type: "place", placement: { at: AT_R1, locked: true, ...both } }]]);
    expect(sentBoardEdits(fake)[0]).toHaveLength(1);
    expect(selected()).toEqual([]);

    await click(renderer, REFERENCE);
    expect(selected()).toEqual([]);
    await click(renderer, R1);
    expect(shownBoxes()).toEqual([["Show reference", false], ["Show value", false]]);
    tick("Show reference");
    await settle();
    expect(sentBoardLabels(fake)).toEqual(["Delete", "Show reference"]);
    expect(shownBoxes()).toEqual([["Show reference", true], ["Show value", false]]);
    expect(r1()?.reference_text).toMatchObject({ at: [0, 1.5], hidden: false });
  });

  it("T-BOARDUI-07 are put back to where the footprint has them", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.drag(above(AT_R1), [13, 22.5], REFERENCE);
    expect(facts()).toEqual([["Text", "R1"], ["Layer", "Front print"], ["Component", "R1"]]);
    await submit("Put back");
    expect(sentBoardLabels(fake)).toEqual(["Put back"]);
    expect(r1()).toMatchObject({ at: AT_R1, reference_text: null });
    expect(putBack().disabled).toBe(true);
    await click(renderer, VALUE);
    expect(facts()).toEqual([["Text", "10k"], ["Layer", "Front body"], ["Component", "R1"]]);
    expect(fields()).toEqual([]);
    expect(putBack().disabled).toBe(true);
  });

  it("T-BOARDUI-07 of a footprint without a component are handled alike", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await mouse.drag(above(AT_HOLE), [5, 5.5], NAME_OF_HOLE);
    expect(sentMoves(fake)).toMatchObject([{ items: [NAME_OF_HOLE], motion: { by: [2, 0] } }]);
    expect(hole()).toMatchObject({ at: AT_HOLE, reference_text: { at: [2, 1.5] } });
    expect(fields()).toEqual([["Reference", "H1"]]);
    expect(facts()).toEqual([["Layer", "Front print"], ["Footprint", "H1"]]);
    await enter("Reference", "H2");
    expect(hole()).toMatchObject({ reference: "H2", reference_text: { at: [2, 1.5] } });
    await key("Delete");
    expect(hole()?.reference_text).toMatchObject({ at: [2, 1.5], hidden: true });
    await click(renderer, HOLE);
    tick("Show reference");
    await settle();
    await click(renderer, NAME_OF_HOLE);
    await submit("Put back");
    expect(hole()?.reference_text).toBeNull();
    expect(sentBoardEdits(fake).map(([edit]) => edit?.type)).toEqual(["draw", "draw", "draw", "draw"]);
    expect(sentBoardLabels(fake)).toEqual(["Change reference", "Delete", "Show reference", "Put back"]);
  });

  it("T-BOARDUI-07 go with the component when that is selected as well, and as long as it lies beside the board", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await click(renderer, REFERENCE);
    await click(renderer, R1, { shiftKey: true });
    await mouse.drag(above(AT_R1), [12, 21.5], REFERENCE);
    expect(sentMoves(fake)).toMatchObject([{ items: [R1], motion: { by: [2, 0] } }]);
    await key("Delete");
    expect(sentBoardEdits(fake)).toEqual([[{ type: "take_off", components: [ITEMS.r1] }]]);
    itemSelection.set({ selected: [] });
    for (const caption of captionsOf(R10)) await click(renderer, caption);
    expect(selected()).toEqual([]);
  });

  it("T-BOARDUI-07 of several components are hidden together", async () => {
    const { fake, renderer } = await openBoard();
    await click(renderer, R1);
    await click(renderer, HOLE, { shiftKey: true });
    tick("Show value");
    await settle();
    expect([r1()?.value_text?.hidden, hole()?.value_text?.hidden]).toEqual([true, true]);
    expect(sentBoardLabels(fake)).toEqual(["Hide value"]);
    await act(undo);
    expect([r1()?.value_text, hole()?.value_text]).toEqual([null, null]);
  });
});
