import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { CIRCLE, openBoard, R1, R10, shownBoard, TITLE, TRACK, VIA } from "../../../../test/support/boardPage";
import { ITEMS, loose } from "../../../../test/support/electronics";
import type { FakeFlatRenderer } from "../../../../test/support/fakeFlatRenderer";
import { click, picture } from "../../../../test/support/flat";
import { fill, holdBack, press } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { Area, BoardEdit, Command, Project } from "../../../shared/contract";
import { itemSelection } from "../../../shared/state/itemSelection";

const AREA = `area:${ITEMS.area}`;
const LOOSE_PAD = "pad:loose:connector:0";
const area: Area = {
  id: ITEMS.area,
  name: "",
  layers: ["F.Cu"],
  outline: [[0, 0], [20, 0], [20, 20]],
  cutouts: [],
  kind: {
    type: "copper",
    net: "LED",
    priority: 0,
    fill: { clearance: 0.5, min_width: 0.25, pads: "spokes", spoke_gap: 0.5, spoke_width: 0.5, islands: "remove" },
  },
};
const connector = loose("connector", "J9", { footprint: ITEMS.resistorFootprint, pads: { "1": "LED" }, at: [30, 20] });

/** Something of every kind has the net LED, and there is something else beside it. */
function everywhere({ boards: [board] }: Project): void {
  if (!board) return;
  const [track, via, drawing] = [board.tracks[0], board.vias[0], board.drawings[0]];
  if (!track || !via || !drawing) throw new Error("The sample has too little copper.");
  board.tracks.push({ ...track, id: ITEMS.missing, net: "GND" });
  via.net = "LED";
  board.areas.push(area);
  board.loose.push(connector);
  Object.assign(drawing, { net: "LED", drawing: { ...drawing.drawing, layer: "F.Cu" } });
}

const ALL = ["open:LED", TRACK, VIA, AREA, CIRCLE, `pad:${R1}:0`, `pad:${R10}:0`, LOOSE_PAD];

/** What stays as it is while everything else is dimmed. */
const lit = (renderer: FakeFlatRenderer) => new Set(renderer.last("setLit")?.[0] as string[]);
const selected = () => itemSelection.get().selected;
const panel = () => screen.getByRole("region", { name: /^Selection/ });
const facts = () => [...panel().querySelectorAll("dd")].map(({ textContent }) => textContent);
const alerts = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);
const showNetButton = () => screen.queryByRole("button", { name: "Show the whole net" });
const edit = (...edits: BoardEdit[]): Command => ({ type: "edit_board", board: ITEMS.board, edits });

async function pressKey(key: string): Promise<void> {
  fireEvent.keyDown(picture(), { key });
  await settle();
  await settle();
}

/** Clicks something and presses the button that leads from there to its net. */
async function showNetOf(renderer: FakeFlatRenderer, item: string): Promise<void> {
  await click(renderer, item);
  await settle();
  press("Show the whole net");
  await settle();
  await settle();
}

describe("T-BOARDUI-43 a net on the board", () => {
  it.each([
    ["a track", TRACK],
    ["a via", VIA],
    ["a copper area", AREA],
    ["a drawing on copper", CIRCLE],
    ["a pad of a component", `pad:${R1}:0`],
    ["a pad of a footprint without a component", LOOSE_PAD],
  ])("T-BOARDUI-43 lights up as a whole from %s", async (_, item) => {
    const { renderer } = await openBoard(everywhere);
    expect(lit(renderer)).toEqual(new Set());
    await showNetOf(renderer, item);
    expect(selected()).toEqual(["net:LED"]);
    expect(lit(renderer)).toEqual(new Set(ALL));
    expect(renderer.count("show")).toBe(0);
  });

  it("T-BOARDUI-43 lights up with N, from what is selected or else from what lies under the pointer", async () => {
    const { renderer, mouse } = await openBoard(everywhere);
    mouse.move([10, 10], `pad:${R1}:0`);
    await pressKey("n");
    expect(selected()).toEqual(["net:LED"]);
    await click(renderer, `track:${ITEMS.missing}`);
    mouse.move([10, 10], TRACK);
    await pressKey("n");
    expect([selected(), lit(renderer)]).toEqual([["net:GND"], new Set(["open:GND", `track:${ITEMS.missing}`])]);
  });

  it("T-BOARDUI-43 is not there for what has none", async () => {
    const { renderer } = await openBoard();
    for (const item of [VIA, CIRCLE, `pad:${R1}:1`]) {
      await click(renderer, item);
      await settle();
      expect(showNetButton()).toBeNull();
    }
    await pressKey("n");
    expect([alerts(), selected()]).toEqual([["This belongs to no net."], [`pad:${R1}:1`]]);
  });

  it("T-BOARDUI-43 counts no more once something else was selected before the app has named it", async () => {
    const { fake, renderer } = await openBoard();
    await click(renderer, TRACK);
    const answer = holdBack(fake, "query_nets", () => ["LED"]);
    fireEvent.keyDown(picture(), { key: "n" });
    await click(renderer, R1);
    await answer();
    expect(selected()).toEqual([R1]);
  });

  it.each([
    ["Escape", () => pressKey("Escape"), []],
    ["a click beside everything", (renderer: FakeFlatRenderer) => click(renderer, undefined), []],
    ["a click on something else", (renderer: FakeFlatRenderer) => click(renderer, R1), [R1]],
  ])("T-BOARDUI-43 goes out with %s", async (_, end, left) => {
    const { renderer } = await openBoard(everywhere);
    await showNetOf(renderer, TRACK);
    await end(renderer);
    expect([selected(), lit(renderer)]).toEqual([left, new Set()]);
  });

  it("T-BOARDUI-43 is told with its pads, its length and its vias", async () => {
    const { renderer } = await openBoard(everywhere);
    await showNetOf(renderer, TRACK);
    expect(facts()).toEqual(["LED", "2", "6.6\u00a0mm", "1"]);
    expect(panel().textContent).toContain("Its copper areas are not in it.");
    await showNetOf(renderer, `track:${ITEMS.missing}`);
    expect(facts()).toEqual(["GND", "0", "5\u00a0mm", "0"]);
    expect(panel().textContent).not.toContain("copper areas");
  });

  it("T-BOARDUI-43 cannot be moved, locked or deleted, but goes to the router", async () => {
    const { renderer } = await openBoard(everywhere);
    await showNetOf(renderer, TRACK);
    const tools = within(screen.getByRole("toolbar", { name: "Board" }));
    for (const name of ["Move", "Turn", "Flip", "Lock", "Delete"]) {
      expect(tools.getByRole<HTMLButtonElement>("button", { name }).disabled).toBe(true);
    }
    const before = shownBoard();
    await pressKey("Delete");
    expect(shownBoard()).toEqual(before);
    press("Route…");
    fill("Route", "Selected nets");
    await settle();
    expect(screen.getByRole("list", { name: "Nets to route" }).textContent).toBe("LED");
  });

  it("T-BOARDUI-43 follows what others change, and goes out when nothing of it is left", async () => {
    const { fake, renderer } = await openBoard(({ boards: [board] }) => {
      if (board?.tracks[0]) board.tracks[0].net = "CLK";
    });
    await showNetOf(renderer, TRACK);
    expect(lit(renderer)).toEqual(new Set(["open:CLK", TRACK]));
    const [track] = shownBoard().tracks;
    if (!track) throw new Error("The track is gone.");
    const asked = fake.count("query_nets");
    await changeAs(fake, "agent", [edit({ type: "lay", tracks: [{ ...track, id: ITEMS.missing }], vias: [] })]);
    expect(lit(renderer)).toEqual(new Set(["open:CLK", TRACK, `track:${ITEMS.missing}`]));
    expect(fake.count("query_nets")).toBe(asked + 1);
    const others = { vias: [], areas: [], texts: [], drawings: [], loose: [] };
    await changeAs(fake, "agent", [edit({ type: "delete", tracks: [ITEMS.track, ITEMS.missing], ...others })]);
    expect([selected(), lit(renderer)]).toEqual([[], new Set()]);
    expect(alerts()).toEqual(["Nothing on this board belongs to the net CLK."]);
  });

  it("T-BOARDUI-43 shows its copper even when the app cannot name the nets of the pads", async () => {
    const { fake, renderer } = await openBoard(everywhere);
    fake.refuse("query_nets", { code: "INTERNAL", message: "The app is confused." });
    await showNetOf(renderer, TRACK);
    expect(lit(renderer)).toEqual(new Set(["open:LED", TRACK, VIA, AREA, CIRCLE]));
    expect(alerts()).toContain("The app is confused.");
    expect(selected()).toEqual(["net:LED"]);
  });

  it("T-BOARDUI-43 asks for the nets of all pads at once, and for none as long as no net is selected", async () => {
    const { fake, renderer } = await openBoard(everywhere);
    await click(renderer, TITLE);
    await settle();
    expect(fake.count("query_nets")).toBe(0);
    await showNetOf(renderer, TRACK);
    const asked = fake.calls.filter(({ command }) => command === "query_nets").map(({ args }) => args.items as string[]);
    expect(asked.map((items) => items.length)).toEqual([7]);
    act(() => itemSelection.set({ selected: [] }));
    await settle();
    expect(fake.count("query_nets")).toBe(1);
  });
});
