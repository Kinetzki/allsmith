import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { AT_R1, didOnBoard, HOLE, openBoard, R1, shownBoard, TRACK, VIA } from "../../../../test/support/boardPage";
import { ITEMS, loose } from "../../../../test/support/electronics";
import { doubleClick, fill, press, submit } from "../../../../test/support/form";
import { lendRenderer } from "../../../../test/support/flat";
import { openInSpace } from "../../../../test/support/inSpace";
import { settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { BoardTool, Project, Remark } from "../../../shared/contract";
import { clearItems, itemSelection } from "../../../shared/state/itemSelection";
import { session } from "../../../shared/state/session";
import { copperOn, newArea } from "../model/areas";
import { showNet } from "../nets/show";

const GROUND = `area:${ITEMS.area}`;
const LOOSE_PAD = "pad:loose:connector:0";

/** Copper of a net all over the board, on these layers. */
const covered =
  (net: string, layers = ["F.Cu", "B.Cu"], id = `${net} area`) =>
  ({ boards: [board] }: Project): void => {
    const outline = [[1, 1], [49, 1], [49, 29], [1, 29]] as [number, number][];
    board?.areas.push({ ...newArea(copperOn(net), "F.Cu", outline), id, layers });
  };
const grounded = covered("GND", undefined, ITEMS.area);

const doubled = ({ boards: [board] }: Project): void => {
  const [track] = board?.tracks ?? [];
  if (track) board?.tracks.push({ ...track, id: ITEMS.missing, from: track.to, to: track.from });
};

const connected = ({ boards: [board] }: Project): void =>
  void board?.loose.push(loose("connector", "J9", { footprint: ITEMS.resistorFootprint, pads: { "1": "LED" }, at: [30, 20] }));

const asked = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "tool_use_on_board").map(({ args }) => args.tool as BoardTool);

const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const form = (name: string) => within(screen.getByRole("form", { name }));
const note = () => within(screen.getByRole("region", { name: "What was done" }));
const said = () => [...note().getByRole("status").children].map(({ textContent }) => textContent);
const listed = (title: string) => within(note().getByRole("group", { name: title }));
const selected = () => itemSelection.get().selected;
const lastStep = () => session.get().snapshot?.undo?.label;

async function select(...items: string[]): Promise<void> {
  act(() => itemSelection.set({ selected: items, sought: null, origin: null }));
  await settle();
}

async function selectNet(net: string): Promise<void> {
  act(() => showNet(net));
  await settle();
  await settle();
}

async function send(name: string): Promise<void> {
  await submit(name);
  await settle();
}

describe("T-BOARDUI-44 rows of vias between copper areas", () => {
  it("T-BOARDUI-44 join all areas of the net that is selected, and are counted", async () => {
    const { fake } = await openBoard(grounded);
    await selectNet("GND");
    press("Stitch with vias…");
    expect(asked(fake)).toEqual([]);
    await send("Add vias");
    expect([said(), lastStep(), shownBoard().vias.length]).toEqual([["135 vias of GND were added."], "Stitch with vias", 136]);
    fill("Distance", "5");
    await send("Add vias");
    const wish = { type: "stitch", net: "GND", area: null };
    expect(asked(fake)).toEqual([{ ...wish, spacing: null }, { ...wish, spacing: 5 }]);
    expect(said()).toEqual(["No via of GND was added."]);
  });

  it("T-BOARDUI-44 leave out places that lead nowhere in particular", async () => {
    await openBoard(grounded);
    await selectNet("GND");
    press("Stitch with vias…");
    await send("Add vias");
    await send("Add vias");
    expect(listed("Left out").getByText("135 places have a via or a pin of GND nearby already.")).toBeDefined();
    expect(listed("Left out").queryByRole("button")).toBeNull();
  });

  it("T-BOARDUI-44 stay in the area that is selected", async () => {
    const { fake } = await openBoard(grounded);
    await select(GROUND);
    press("Stitch with vias…");
    expect(form("Stitch with vias").getByText(/^They join this copper area of GND/)).toBeDefined();
    await send("Add vias");
    expect(asked(fake)).toEqual([{ type: "stitch", net: "GND", area: GROUND, spacing: null }]);
  });

  it.each<[string, boolean, ((project: Project) => void)[]]>([
    ["a net without any", false, [covered("+5V")]],
    ["areas on one layer", false, [covered("LED", ["F.Cu"]), covered("LED", ["F.Cu"], "other")]],
    ["an area on each side", true, [covered("LED", ["F.Cu"]), covered("LED", ["B.Cu"], "other")]],
    ["one area on all layers", true, [covered("LED", ["*.Cu"])]],
  ])("T-BOARDUI-44 need areas on two layers: %s", async (_, isOffered, prepare) => {
    await openBoard(...prepare);
    await selectNet("LED");
    const { disabled, title } = button("Stitch with vias…");
    expect([disabled, title]).toEqual(isOffered ? [false, ""] : [true, "Needs copper areas of this net on two layers"]);
  });
});

describe("T-BOARDUI-44 rows of vias along tracks", () => {
  it("T-BOARDUI-44 belong to ground, or to another net with areas on two layers", async () => {
    const { fake } = await openBoard(covered("+5V"), covered("CLK", ["F.Cu"]), covered("LED"), grounded);
    await select(TRACK);
    press("Line with vias…");
    const nets = screen.getByLabelText<HTMLSelectElement>("Net of the vias");
    expect([...nets.options].map(({ text }) => text)).toEqual(["GND", "+5V"]);
    await send("Add vias");
    fill("Net of the vias", "+5V");
    fill("Distance", "1");
    await send("Add vias");
    const wish = { type: "line_with_vias", tracks: [TRACK] };
    expect(asked(fake)).toEqual([{ ...wish, net: "GND", spacing: null }, { ...wish, net: "+5V", spacing: 1 }]);
    expect(said()).toEqual(["10 vias of +5V were added."]);
  });

  it("T-BOARDUI-44 are not offered without such a net", async () => {
    await openBoard(covered("LED"), covered("GND", ["B.Cu"]));
    await select(TRACK);
    expect(button("Line with vias…").disabled).toBe(true);
    await select(VIA);
    expect(screen.queryByRole("button", { name: "Line with vias…" })).toBeNull();
  });

  it("T-BOARDUI-44 cannot shield tracks of their own net", async () => {
    await openBoard(grounded, ({ boards: [board] }) => {
      const [track] = board?.tracks ?? [];
      if (track) board?.tracks.push({ ...track, id: ITEMS.missing, net: "GND" });
    });
    await select(TRACK);
    press("Line with vias…");
    await select(TRACK, `track:${ITEMS.missing}`);
    expect(form("Line tracks with vias").getByText(/^No other net has copper areas on two layers/)).toBeDefined();
    expect(button("Add vias").disabled).toBe(true);
  });
});

describe("T-BOARDUI-44 vias under a pad", () => {
  it.each([
    ["a component", `pad:${R1}:0`, "R1.1"],
    ["a footprint without a component", LOOSE_PAD, "J9.1"],
  ])("T-BOARDUI-44 lead the heat of a pad of %s away, with a word about solder", async (_, pad, name) => {
    const { fake } = await openBoard(connected);
    await select(pad);
    press("Set vias under it…");
    expect(form("Set vias under a pad").getByText(`They lead the heat of ${name} to the other layers.`)).toBeDefined();
    fill("Distance", "0.8");
    await send("Add vias");
    expect(asked(fake)).toEqual([{ type: "heat_vias", pad, spacing: 0.8 }]);
    const words = "Vias in a pad draw solder away from it, unless the manufacturer fills them.";
    await submit(words);
    expect([said(), selected()]).toEqual([["1 via of LED was added."], [pad]]);
  });

  it.each<[string, string, (project: Project) => void]>([
    ["without a net", `pad:${R1}:1`, () => undefined],
    ["without a number", `pad:${HOLE}:0`, () => undefined],
    [
      "with a hole of its own",
      `pad:${R1}:0`,
      ({ footprints: [resistor] }) => void (resistor?.pads[0] && Object.assign(resistor.pads[0], { kind: "through", hole: [0.4, 0.4] })),
    ],
  ])("T-BOARDUI-44 are not offered for one %s", async (_, pad, prepare) => {
    await openBoard(prepare);
    await select(pad);
    await settle();
    expect(screen.getByRole("region", { name: "Selection" }).textContent).toContain("Pad");
    expect(screen.queryByRole("button", { name: "Set vias under it…" })).toBeNull();
  });
});

describe("T-BOARDUI-44 tracks of a net", () => {
  it("T-BOARDUI-44 get wider", async () => {
    const { fake } = await openBoard();
    await selectNet("LED");
    press("Widen tracks…");
    await send("Widen");
    fill("Width", "2");
    await send("Widen");
    const wish = { type: "widen", nets: ["LED"] };
    expect(asked(fake)).toEqual([{ ...wish, width: 1 }, { ...wish, width: 2 }]);
    expect([said(), lastStep(), shownBoard().tracks[0]?.width]).toEqual([["1 track is 2 mm wide now."], "Widen tracks", 2]);
    fill("Width", "wide");
    expect(button("Widen").disabled).toBe(true);
  });

  it("T-BOARDUI-45 get as wide as their current asks for, unless something else is typed", async () => {
    const { fake } = await openBoard(({ boards: [board] }) => {
      if (board) board.rules.classes = [{ name: "Power", class: { ...board.rules.default, current: 5 }, nets: ["LED"] }];
    });
    await selectNet("LED");
    press("Widen tracks…");
    const width = screen.getByLabelText<HTMLInputElement>("Width");
    expect([width.value, width.placeholder]).toEqual(["", "For 5\u00a0A"]);
    const about = () => form("Widen tracks").getByText(/^Tracks of LED/).textContent;
    expect(about()).toContain("get as wide as 5\u00a0A ask for, or as wide as the rules allow.");
    await send("Widen");
    expect(said()).toEqual(["1 track is wide enough for the current now."]);
    fill("Width", "3");
    expect(about()).toContain("get this wide,");
    await send("Widen");
    fill("Width", "");
    await send("Widen");
    expect(said()).toEqual(["All of the tracks are wide enough for the current already."]);
    const wish = { type: "widen", nets: ["LED"] };
    expect(asked(fake)).toEqual([{ ...wish, width: null }, { ...wish, width: 3 }, { ...wish, width: null }]);
  });

  it("T-BOARDUI-44 are cleaned up at once, or those of the whole board from the router's panel", async () => {
    const { fake } = await openBoard(doubled);
    await selectNet("LED");
    await send("Clean up tracks");
    expect([said(), lastStep(), shownBoard().tracks.length]).toEqual([["1 doubled track was removed."], "Clean up tracks", 1]);
    act(clearItems);
    press("Route…");
    await settle();
    await send("Clean up tracks");
    expect(asked(fake)).toEqual([{ type: "clean_up", nets: ["LED"] }, { type: "clean_up", nets: [] }]);
    expect(said()).toEqual(["There was nothing to clean up."]);
  });

  it("T-BOARDUI-44 have to be there", async () => {
    await openBoard(grounded, ({ boards: [board] }) => void board?.vias.splice(0));
    await selectNet("GND");
    expect([button("Widen tracks…").title, button("Clean up tracks").disabled]).toEqual(["This net has no tracks", true]);
  });

  it("T-BOARDUI-44 say why something was refused: over the board, or in the panel it came from", async () => {
    const { fake } = await openBoard();
    fake.refuse("tool_use_on_board", { code: "BOARD_BUSY", message: "the router works on this board" });
    await selectNet("LED");
    await send("Clean up tracks");
    expect(screen.getByRole("alert").textContent).toBe("The router works on this board.");
    act(clearItems);
    press("Route…");
    await settle();
    await send("Clean up tracks");
    const panel = within(screen.getByRole("region", { name: "Router" }));
    expect(panel.getByRole("alert").textContent).toBe("The router works on this board.");
  });
});

describe("T-BOARDUI-44 each of these tools", () => {
  const about = (items: string[], what: string): Remark => ({ items, what, reason: "is still as wide as before" });

  it.each<[string, string[], unknown[]]>([
    ["a track", [TRACK], [11.5, 12, 5, true]],
    ["a track and a via", [TRACK, VIA], [15.75, 11, 9.25, true]],
    ["a pad", [`pad:${R1}:0`], [...AT_R1, 5, true]],
  ])("T-BOARDUI-44 leads to what it left out: %s", async (_, items, place) => {
    const { fake, renderer } = await openBoard();
    const [told, other] = [about(items, "1 track"), about([VIA], "1 via")];
    fake.on("tool_use_on_board", () => didOnBoard({ summary: ["1 track is wider now", "2 are not"], left_out: [told, other] }));
    await selectNet("LED");
    await send("Clean up tracks");
    expect(said()).toEqual(["1 track is wider now.", "2 are not."]);
    await submit("1 track is still as wide as before.");
    expect(selected()).toEqual(items);
    expect(renderer.last("show")).toEqual(place);
  });

  it.each<[string, () => Promise<void>, string]>([
    ["Stitch with vias…", () => selectNet("GND"), "Select a net or one of its copper areas."],
    ["Line with vias…", () => select(TRACK), "Select the tracks that vias are to line."],
    ["Set vias under it…", () => select(`pad:${R1}:0`), "Select one pad."],
    ["Widen tracks…", () => selectNet("LED"), "Select a net."],
  ])("T-BOARDUI-44 says what to select once nothing is selected any more: %s", async (name, choose, words) => {
    await openBoard(grounded);
    await choose();
    await submit(name);
    const open = within(screen.getByRole("form"));
    const send = () => open.getByRole<HTMLButtonElement>("button", { name: /^(Add vias|Widen)$/ });
    expect(send().disabled).toBe(false);
    act(clearItems);
    await settle();
    expect(open.getByText(words)).toBeDefined();
    expect(send().disabled).toBe(true);
  });

  it("T-BOARDUI-44 takes what the last one did away when its form opens", async () => {
    await openBoard(doubled);
    const isTold = () => screen.queryByRole("region", { name: "What was done" }) !== null;
    await selectNet("LED");
    await send("Clean up tracks");
    expect(isTold()).toBe(true);
    press("Widen tracks…");
    expect(isTold()).toBe(false);
    await send("Widen");
    expect(isTold()).toBe(true);
    act(clearItems);
    press("Route…");
    await settle();
    expect(isTold()).toBe(false);
  });

  it("T-BOARDUI-44 works once for a double click", async () => {
    const { fake } = await openBoard(doubled, grounded);
    await selectNet("LED");
    await doubleClick(() => button("Clean up tracks"));
    expect(said()).toEqual(["1 doubled track was removed."]);
    await selectNet("GND");
    press("Stitch with vias…");
    await doubleClick(() => button("Add vias"));
    expect(said()).toEqual(["135 vias of GND were added."]);
    act(clearItems);
    press("Route…");
    await settle();
    await doubleClick(() => button("Clean up tracks"));
    expect(asked(fake).map(({ type }) => type)).toEqual(["clean_up", "stitch", "clean_up"]);
  });

  it.each(["Clean up tracks", "Widen tracks…"])("T-BOARDUI-44 leads from 3D to the flat board: %s", async (name) => {
    await openInSpace(doubled);
    await selectNet("LED");
    lendRenderer();
    await send(name);
    await settle();
    expect(screen.getByRole("application", { name: "Board Blinker board" })).toBeDefined();
    if (name === "Clean up tracks") expect(said()).toEqual(["1 doubled track was removed."]);
    else expect(form("Widen tracks").getByLabelText("Width")).toBeDefined();
  });
});
