import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import {
  AT_R1,
  guides,
  openBoard,
  R1,
  sentBoardEdits,
  sentBoardLabels,
  shownBoard,
  withoutEdge,
} from "../../../test/support/boardPage";
import { openTool } from "../../../test/support/circuitPage";
import { ITEMS } from "../../../test/support/electronics";
import { fill, holdBack, holdBackChanges, submit } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";
import { changeAs, settle } from "../../../test/support/open";
import type { Area, AreaKind, Project } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { itemSelection } from "../../shared/state/itemSelection";

const AREA = `area:${ITEMS.area}`;
/** The first pad of R1, which belongs to LED. */
const PAD: Vec2 = [9.2, 20];
const SQUARE: Vec2[] = [[0, 0], [20, 0], [20, 20], [0, 20]];
const usual = { clearance: 0.5, min_width: 0.25, pads: "spokes", spoke_gap: 0.5, spoke_width: 0.5, islands: "remove" } as const;
const copper = (net: string | null): AreaKind => ({ type: "copper", net, priority: 0, fill: usual });

const hint = () => document.querySelector(".fl-hint")?.textContent;
const note = () => screen.queryByRole("alert")?.textContent;
const net = () => screen.getByLabelText<HTMLInputElement>("Net");
const draw = (content: Partial<Area>) => [
  { type: "draw", areas: [expect.objectContaining(content)], texts: [], drawings: [], loose: [] },
];

const openDrawing = async (...prepare: ((project: Project) => void)[]) => {
  const opened = await openBoard(...prepare);
  await key("z");
  return opened;
};
type Mouse = Awaited<ReturnType<typeof openBoard>>["mouse"];

/** Three corners, of which the first lies on the pad, and the click that closes them. */
async function drawTriangle(mouse: Mouse): Promise<void> {
  await mouse.click(PAD, `pad:${R1}:0`);
  await mouse.click([30, 20]);
  await mouse.click([30, 5]);
  await mouse.click(PAD);
  await settle();
}
const TRIANGLE: Vec2[] = [PAD, [30, 20], [30, 5]];

describe("T-BOARDUI-04: drawing areas", () => {
  it("takes the net of what the first corner lies on, and is ready for the next area", async () => {
    const { fake, mouse } = await openDrawing();
    expect(openTool()).toEqual(["Copper area"]);
    await mouse.click(PAD, `pad:${R1}:0`);
    expect(net().value).toBe("LED");
    await mouse.click([30, 20]);
    await mouse.click([30, 5]);
    await mouse.click(PAD);
    await settle();
    expect(sentBoardEdits(fake)).toEqual([
      draw({ name: "", layers: ["F.Cu"], outline: TRIANGLE, cutouts: [], kind: copper("LED") }),
    ]);
    expect(sentBoardLabels(fake)).toEqual(["Draw copper area"]);
    expect([openTool(), net().value]).toEqual([["Copper area"], ""]);
    expect(shownBoard().areas).toHaveLength(1);
  });

  it("covers the whole board at once, on the layer on top and with the net that was typed", async () => {
    const { fake } = await openDrawing();
    const whole = () => screen.getByRole<HTMLButtonElement>("button", { name: "Whole board" });
    expect(whole().disabled).toBe(true);
    expect([...(net().list?.options ?? [])].map(({ value }) => value)).toEqual(["GND", "LED"]);
    fill("Net", "GND");
    await key("PageDown");
    await submit("Whole board");
    const edge: Vec2[] = [[0, 0], [50, 0], [50, 30], [0, 30]];
    expect(sentBoardEdits(fake)).toEqual([draw({ layers: ["B.Cu"], outline: edge, kind: copper("GND") })]);
    expect(net().value).toBe("GND");
  });

  it("keeps tracks, vias and copper out of an area, for which no net is asked", async () => {
    const { fake, mouse } = await openDrawing();
    fill("Use", "Keep out");
    expect(screen.queryByLabelText("Net")).toBeNull();
    await drawTriangle(mouse);
    const forbids = { tracks: true, vias: true, pads: false, areas: true, components: false };
    expect(sentBoardEdits(fake)).toEqual([draw({ outline: TRIANGLE, kind: { type: "keepout", forbids } })]);
    expect(sentBoardLabels(fake)).toEqual(["Draw keep-out area"]);
  });

  it("goes around everything on a board without an edge", async () => {
    const { fake } = await openDrawing(withoutEdge, ({ boards }) => {
      Object.assign(boards[0] ?? {}, { placements: [], loose: [], tracks: [], drawings: [] });
    });
    fill("Use", "Keep out");
    await submit("Whole board");
    // Only the via of the sample is left.
    expect(sentBoardEdits(fake)).toEqual([draw({ outline: [[19.6, 9.6], [20.4, 9.6], [20.4, 10.4], [19.6, 10.4]] })]);
  });

  it("does not make a net up, and keeps the corners", async () => {
    const { fake, renderer, mouse } = await openDrawing();
    fill("Net", "GDN");
    await drawTriangle(mouse);
    expect([note(), sentBoardEdits(fake)]).toEqual(["This board has no net called GDN.", []]);
    expect(guides(renderer).slice(0, 2)).toEqual([[PAD, [30, 20]], [[30, 20], [30, 5]]]);
    fill("Net", "GND");
    expect(note()).toBeUndefined();
    await key("Enter");
    expect(sentBoardEdits(fake)).toEqual([draw({ kind: copper("GND") })]);
  });

  it("gives the corners back when the area is refused", async () => {
    const { fake, mouse } = await openDrawing();
    fake.refuse("change_apply", { code: "NOT_ALLOWED", message: "An agent is working on this project." });
    await drawTriangle(mouse);
    expect(note()).toBe("An agent is working on this project.");
    expect(hint()).toMatch(/^Click the first corner/);
    expect(net().value).toBe("LED");
  });

  it("waits for a net that the app is slow to name", async () => {
    const { fake, mouse } = await openDrawing();
    const answer = holdBack(fake, "query_nets", () => ["LED"]);
    await drawTriangle(mouse);
    expect([sentBoardEdits(fake), net().value]).toEqual([[], ""]);
    await answer();
    expect(sentBoardEdits(fake)).toEqual([draw({ kind: copper("LED") })]);
  });

  it("makes no area without its net when the app cannot name it", async () => {
    const { fake, mouse } = await openDrawing();
    fake.refuse("query_nets", { code: "INTERNAL", message: "The app is confused." });
    await drawTriangle(mouse);
    expect([note(), sentBoardEdits(fake)]).toEqual(["The app is confused.", []]);
    expect(hint()).toMatch(/^Click the first corner/);
  });

  it("says so while the outline crosses itself, and makes the area all the same", async () => {
    const { fake, mouse } = await openDrawing();
    const crossed = "The outline crosses itself. Like this a part of the area stays empty.";
    for (const corner of [[0, 0], [20, 20], [20, 0]] as Vec2[]) await mouse.click(corner);
    mouse.move([30, -5]);
    await settle();
    expect(hint()).toMatch(/^Click the first corner/);
    mouse.move([0, 20]);
    await settle();
    expect(hint()).toBe(crossed);
    await mouse.click([0, 20]);
    await key("Enter");
    expect(sentBoardEdits(fake)).toEqual([draw({ outline: [[0, 0], [20, 20], [20, 0], [0, 20]] })]);
    expect(hint()).toMatch(/^Click the corners/);
  });

  it("T-BOARDUI-08 takes the net of the copper below also where the first corner lies inside a footprint", async () => {
    const { mouse } = await openDrawing(({ boards }) =>
      boards[0]?.areas.push({ id: ITEMS.area, name: "", layers: ["B.Cu"], outline: SQUARE, cutouts: [], kind: copper("GND") }),
    );
    await mouse.click(AT_R1, AREA);
    expect(net().value).toBe("GND");
  });

  it("goes without a net where the first corner lies on nothing", async () => {
    const { fake, mouse } = await openDrawing();
    for (const corner of SQUARE) await mouse.click(corner);
    await mouse.click([0, 0]);
    await settle();
    expect(sentBoardEdits(fake)).toEqual([draw({ outline: SQUARE, kind: copper(null) })]);
  });
});

describe("T-BOARDUI-04: the corners of an area", () => {
  const withArea = ({ boards }: Project) => {
    const area: Area = { id: ITEMS.area, name: "Ground", layers: ["F.Cu"], outline: SQUARE, cutouts: [], kind: copper("GND") };
    boards[0]?.areas.push(area);
  };
  const openArea = async () => {
    const opened = await openBoard(withArea);
    await opened.mouse.click([5, 5], AREA);
    return opened;
  };
  const outline = () => shownBoard().areas[0]?.outline;

  beforeEach(() => itemSelection.set({ selected: [] }));

  it("move, are added and taken away, with one change each", async () => {
    const { fake, mouse } = await openArea();
    expect(hint()).toMatch(/^Drag a corner/);
    await mouse.drag([20, 0], [25.04, 1], AREA);
    await settle();
    expect(outline()).toEqual([[0, 0], [25, 1], [20, 20], [0, 20]]);
    await mouse.drag([0, 10], [-5, 10], AREA);
    await settle();
    expect(outline()).toEqual([[0, 0], [25, 1], [20, 20], [0, 20], [-5, 10]]);
    mouse.move([20, 20], AREA);
    await key("Delete");
    await settle();
    expect(outline()).toEqual([[0, 0], [25, 1], [0, 20], [-5, 10]]);
    expect(sentBoardLabels(fake)).toEqual(["Move corner", "Add corner", "Remove corner"]);
    expect(shownBoard().areas[0]).toMatchObject({ name: "Ground", kind: copper("GND") });
  });

  it("show the new sides until the picture has them", async () => {
    const { fake, renderer, mouse } = await openArea();
    const answer = holdBackChanges(fake);
    mouse.press([20, 0], AREA);
    mouse.pull([25, 0]);
    const sides = [[[0, 0], [25, 0]], [[20, 20], [25, 0]]];
    expect(guides(renderer).slice(0, 2)).toEqual(sides);
    await mouse.release([25, 0]);
    expect(guides(renderer).slice(0, 2)).toEqual(sides);
    await answer();
    await settle();
    expect(guides(renderer)).not.toContainEqual(sides[1]);
  });

  it("say so when the outline crosses itself, while they are dragged and afterwards", async () => {
    const { mouse } = await openArea();
    mouse.press([20, 0], AREA);
    mouse.pull([10, 25]);
    await settle();
    expect(hint()).toMatch(/^The outline crosses itself/);
    await mouse.release([10, 25]);
    await settle();
    expect([outline()?.[1], hint()]).toEqual([[10, 25], "The outline crosses itself. Like this a part of the area stays empty."]);
  });

  it("belong to the whole area again when something else is selected as well", async () => {
    const { fake, mouse } = await openArea();
    itemSelection.set({ selected: [AREA, R1] });
    await settle();
    expect(hint()).toBeUndefined();
    mouse.move([20, 20], AREA);
    await key("Delete");
    expect(shownBoard().areas).toEqual([]);
    expect(sentBoardLabels(fake)).toEqual(["Delete"]);
  });

  it("are let go of when an agent deletes the area", async () => {
    const { fake, mouse } = await openArea();
    mouse.press([20, 0], AREA);
    mouse.pull([25, 0]);
    const nothing = { tracks: [], vias: [], texts: [], drawings: [], loose: [] };
    await changeAs(fake, "agent", [
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "delete", areas: [ITEMS.area], ...nothing }] },
    ]);
    expect(note()).toBe("What you were moving was deleted meanwhile.");
    await mouse.release([25, 0]);
    expect(sentBoardEdits(fake)).toHaveLength(0);
  });

  it("do not undo what an agent did to them meanwhile", async () => {
    const { fake, mouse } = await openArea();
    mouse.press([20, 0], AREA);
    mouse.pull([25, 0]);
    const area = { ...shownBoard().areas[0]!, outline: SQUARE.slice(0, 3) };
    await changeAs(fake, "agent", [
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "draw", areas: [area], texts: [], drawings: [], loose: [] }] },
    ]);
    await mouse.release([25, 0]);
    expect(note()).toBe("The area was changed meanwhile. Nothing was moved.");
    expect([sentBoardEdits(fake), outline()]).toEqual([[], SQUARE.slice(0, 3)]);
  });

  it("stay when the drag is given up", async () => {
    const { fake, mouse } = await openArea();
    mouse.press([20, 0], AREA);
    mouse.pull([25, 0]);
    await key("Escape");
    fireEvent.pointerUp(document.body);
    await mouse.release([25, 0]);
    expect([sentBoardEdits(fake), outline()]).toEqual([[], SQUARE]);
    expect(itemSelection.get().selected).toEqual([AREA]);
  });
});
