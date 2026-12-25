import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import {
  copper,
  openBoard,
  place,
  R1,
  R10,
  sentBoardEdits,
  sentBoardLabels,
  shownBoard,
  shownView,
  strokes,
  TRACK,
} from "../../../test/support/boardPage";
import { openTool } from "../../../test/support/circuitPage";
import { ITEMS } from "../../../test/support/electronics";
import { fill, holdBack, submit } from "../../../test/support/form";
import { readable } from "../../../test/support/ids";
import { key } from "../../../test/support/mouse";
import { changeAs, settle } from "../../../test/support/open";
import { trackTo } from "../../dev/tracking";
import type { BoardEdit, Project, Track, TrackRequest } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { undo } from "../../shared/state/session";

/** The first pads of R1 and R10, which belong together. The other pad of R1 has no net. */
const PAD: Vec2 = [9.2, 20];
const FAR_PAD: Vec2 = [39.2, 20];
const FRONT = [200, 52, 52, 255];
const BACK = [77, 127, 196, 255];
const RED = [255, 0, 0, 255];

const open = async (...prepare: ((project: Project) => void)[]) => {
  const opened = await openBoard(place(ITEMS.r10, 40, 20), ...prepare);
  await key("x");
  return opened;
};

const piece = (from: Vec2, to: Vec2, content: Partial<Track> = {}) =>
  expect.objectContaining({ net: "LED", layer: "F.Cu", width: 0.25, from, to, ...content }) as Track;
const lay = (tracks: Track[], vias: unknown[] = []) => [{ type: "lay", tracks, vias }];
const hint = () => document.querySelector(".fl-hint")?.textContent;
const note = () => screen.queryByRole("alert")?.textContent;
const highlighted = (renderer: { last(name: string): unknown[] | undefined }) => renderer.last("setHighlight")?.[0];
/** The pieces that were asked for, one entry for each change. */
const laid = (edits: BoardEdit[][]) => edits.flat().flatMap((edit) => (edit.type === "lay" ? [edit.tracks.map(({ from, to }) => [from, to])] : []));

describe("T-BOARDUI-02: drawing a track", () => {
  it("marks before the first click where it would begin", async () => {
    const { fake, renderer, mouse } = await open();
    expect(openTool()).toEqual(["Track"]);
    mouse.move([9.4, 20.1]);
    await settle();
    expect(hint()).toBe("Click where the track begins.");
    expect(highlighted(renderer)).toBe(`pad:${R1}:0`);
    const [first] = strokes(renderer);
    // A square of 4 pixels to each side of the pad, where 5 pixels are a millimetre.
    expect(first).toEqual({ from: [8.4, 19.2], to: [10, 19.2], width: 0, color: FRONT });
    // What is 8 pixels away counts as lying under the pointer.
    const asked = fake.calls.filter(({ command }) => command === "query_track").at(-1);
    expect(asked?.args.request).toMatchObject({ start: null, pointer: [9.4, 20.1], layer: "F.Cu", grid: 0.1, reach: 1.6 });
  });

  it("follows the pointer in its colour and width, lays with each click, and ends at a pad of its net", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([20.04, 25]);
    await settle();
    expect(copper(renderer)).toEqual([{ from: PAD, to: [20, 25], width: 0.25, color: FRONT }]);
    expect(sentBoardEdits(fake)).toEqual([]);

    await mouse.click([20.04, 25]);
    mouse.move([25, 25]);
    await settle();
    expect(copper(renderer).map(({ from, to }) => [from, to])).toEqual([[[20, 25], [25, 25]]]);
    await mouse.click(FAR_PAD);
    expect(sentBoardEdits(fake)).toEqual([lay([piece(PAD, [20, 25])]), lay([piece([20, 25], FAR_PAD)])]);
    expect(sentBoardLabels(fake)).toEqual(["Draw track", "Draw track"]);

    mouse.move([45, 25]);
    await settle();
    expect(copper(renderer)).toEqual([]);
    expect(openTool()).toEqual(["Track"]);
    await act(undo);
    expect(shownBoard().tracks).toHaveLength(2);
  });

  it("is red with the reason and what is in the way where it is too close, and a click there lays nothing", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([33, 13]);
    await settle();
    expect(copper(renderer).map(({ color }) => color)).toEqual([RED]);
    expect(hint()).toBe("The track is 0.05 mm away from its neighbour, but 0.2 mm are needed.");
    expect(highlighted(renderer)).toBe(`pad:${R10}:0`);
    await mouse.click([33, 13]);
    expect(sentBoardEdits(fake)).toEqual([]);

    mouse.move([20, 25]);
    await settle();
    expect(copper(renderer)).toEqual([{ from: PAD, to: [20, 25], width: 0.25, color: FRONT }]);
    expect(hint()).toContain("Click a pad, a via or a track to end it.");
  });

  it("goes on on the other side after V, through a via at the pointer", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await key("v");
    expect(sentBoardEdits(fake)).toEqual([
      lay(
        [piece(PAD, [20, 25])],
        [expect.objectContaining({ net: "LED", at: [20, 25], diameter: 0.6, hole: 0.3, from: "F.Cu", to: "B.Cu" })],
      ),
    ]);
    expect(shownView(fake).top).toBe("B.Cu");
    mouse.move([30, 25]);
    await settle();
    expect(copper(renderer)).toEqual([{ from: [20, 25], to: [30, 25], width: 0.25, color: BACK }]);
    // There is a via already, so that none is needed to go back.
    mouse.move([20, 25]);
    await key("v");
    expect(sentBoardEdits(fake)).toHaveLength(1);
    expect(shownView(fake).top).toBe("F.Cu");
  });

  it("offers the layers at the pointer when there are more than two", async () => {
    const { fake, mouse } = await open(({ boards }) => Object.assign(boards[0] ?? {}, { copper_layers: 4 }));
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await key("v");
    const offered = screen.getAllByRole("menuitem").map(({ textContent }) => textContent);
    expect(offered).toEqual(["Inner copper 1", "Inner copper 2", "Back copper"]);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect([screen.queryByRole("menu"), sentBoardEdits(fake)]).toEqual([null, []]);

    await key("v");
    fireEvent.click(screen.getByRole("menuitem", { name: "Inner copper 2" }));
    await settle();
    expect(sentBoardEdits(fake)).toHaveLength(1);
    expect(shownView(fake).top).toBe("In2.Cu");
    // The keys for the layers lead the track there as well.
    mouse.move([30, 25]);
    await key("PageDown");
    expect(laid(sentBoardEdits(fake))[1]).toEqual([[[20, 25], [30, 25]]]);
    expect(shownView(fake).top).toBe("B.Cu");
  });

  it("says why a via has no room, and stays on its layer", async () => {
    const { fake, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([33, 13]);
    await key("v");
    expect(note()).toContain("The track is 0.05 mm away from its neighbour");
    expect([sentBoardEdits(fake), shownView(fake).top]).toEqual([[], "F.Cu"]);
  });

  it.each(["Enter", "a double click"])("ends at the pointer with %s", async (way) => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    if (way === "Enter") {
      mouse.move([20, 25]);
      await key("Enter");
    } else await mouse.doubleClick([20, 25]);
    expect(sentBoardEdits(fake)).toEqual([lay([piece(PAD, [20, 25])])]);
    mouse.move([25, 25]);
    await settle();
    expect(copper(renderer)).toEqual([]);
  });

  it("does not begin again with the second press of a double click at a pad", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    await mouse.doubleClick(FAR_PAD);
    mouse.move([30, 25]);
    await settle();
    expect(copper(renderer)).toEqual([]);
    expect(sentBoardEdits(fake)).toHaveLength(1);
  });

  it("asks for the other bend after a slash", async () => {
    const { fake, mouse } = await open();
    const bends = () => fake.calls.flatMap(({ command, args }) => (command === "query_track" ? (args.request as TrackRequest).bend : []));
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await key("/");
    expect([bends()[0], bends().at(-1)]).toEqual(["straight", "diagonal"]);
  });

  it("is put away with Escape, and then the tool", async () => {
    const { renderer, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await settle();
    await key("Escape");
    expect([copper(renderer), openTool()]).toEqual([[], ["Track"]]);
    await key("Escape");
    expect(openTool()).toEqual(["Select"]);
  });

  it("goes on the front copper when something else is on top, and says so", async () => {
    const { fake, mouse } = await open();
    fireEvent.click(screen.getByRole("button", { name: /^Front print/ }));
    expect(hint()).toBe("Click where the track begins. It goes on the front copper, because no copper is on top.");
    await mouse.click(PAD);
    expect(shownView(fake).top).toBe("F.Cu");
  });
});

describe("T-BOARDUI-02: an answer that comes late", () => {
  const holdTracks = (fake: Awaited<ReturnType<typeof open>>["fake"]) =>
    holdBack(fake, "query_track", ({ board, request }) => trackTo(fake.project, board as string, request as TrackRequest));

  it("leaves the last preview where it is, and is asked for the latest place only", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await settle();
    const answer = holdTracks(fake);
    const count = fake.count("query_track");
    mouse.move([21, 25]);
    mouse.move([22, 25]);
    mouse.move([23, 25]);
    expect(copper(renderer).map(({ to }) => to)).toEqual([[20, 25]]);
    await answer();
    expect(copper(renderer).map(({ to }) => to)).toEqual([[21, 25]]);
    await answer();
    expect(copper(renderer).map(({ to }) => to)).toEqual([[23, 25]]);
    expect(fake.count("query_track")).toBe(count + 2);
  });

  it("is thrown away when it is older than a click, which lays where the click was", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    const answer = holdTracks(fake);
    mouse.move([15, 25]);
    await mouse.click([20, 25]);
    await answer();
    expect([copper(renderer), sentBoardEdits(fake)]).toEqual([[], []]);
    await answer();
    expect(laid(sentBoardEdits(fake))).toEqual([[[PAD, [20, 25]]]]);
  });

  it("lays nothing any more when the track was put away meanwhile", async () => {
    const { fake, mouse } = await open();
    await mouse.click(PAD);
    const answer = holdTracks(fake);
    await mouse.click([20, 25]);
    await key("Escape");
    await answer();
    expect(sentBoardEdits(fake)).toEqual([]);
  });
});

describe("T-BOARDUI-02: taking pieces back", () => {
  it("goes back piece by piece with Backspace, and then puts the track away", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    await mouse.click([20, 25]);
    await mouse.click([25, 25]);
    expect(shownBoard().tracks).toHaveLength(3);
    await key("Backspace");
    expect(shownBoard().tracks).toHaveLength(2);
    expect(copper(renderer).map(({ from }) => from)).toEqual([[20, 25]]);
    await key("Backspace");
    expect(shownBoard().tracks).toHaveLength(1);
    expect(copper(renderer).map(({ from }) => from)).toEqual([PAD]);
    await key("Backspace");
    expect(copper(renderer)).toEqual([]);
    expect(fake.count("change_undo")).toBe(2);
  });

  it("does the same when the user takes them back with Undo", async () => {
    const { renderer, mouse } = await open();
    await mouse.click(PAD);
    await mouse.click([20, 25]);
    await act(undo);
    await settle();
    expect(copper(renderer).map(({ from }) => from)).toEqual([PAD]);
  });

  it("leaves alone what an agent did since", async () => {
    const { fake, mouse } = await open();
    await mouse.click(PAD);
    await mouse.click([20, 25]);
    await changeAs(fake, "agent", [{ type: "rename_board", board: ITEMS.board, name: "Other" }]);
    await key("Backspace");
    expect(note()).toBe("Something else was changed since. Undo takes that back first.");
    expect(fake.count("change_undo")).toBe(0);
  });

  it("begins where it was when the pieces are refused", async () => {
    const { fake, renderer, mouse } = await open();
    await mouse.click(PAD);
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "no room" });
    await mouse.click([20, 25]);
    expect(note()).toBe("No room.");
    fake.off("change_apply");
    mouse.move([20, 26]);
    await settle();
    expect(copper(renderer).map(({ from }) => from)).toEqual([PAD]);
  });
});

describe("T-BOARDUI-02: the width of a track", () => {
  it("is that of its net class, or as typed until that is taken back", async () => {
    const { fake, renderer, mouse } = await open(({ boards }) =>
      boards[0]?.rules.classes.push({
        name: "Power",
        class: { clearance: 0.3, track_width: 0.8, via_diameter: 1, via_hole: 0.5 },
        nets: ["LED"],
      }),
    );
    const width = () => screen.getByLabelText<HTMLInputElement>("Width").value;
    expect(width()).toBe("0.25");
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await settle();
    expect([width(), copper(renderer)[0]?.width]).toEqual(["0.8", 0.8]);
    expect(screen.getByText("As the class Power says.")).toBeDefined();

    fill("Width", "20 mil");
    await settle();
    expect(copper(renderer)[0]?.width).toBe(0.508);
    await mouse.click([20, 25]);
    expect(sentBoardEdits(fake)).toEqual([lay([piece(PAD, [20, 25], { width: 0.508 })])]);
    await key("Escape");
    await key("Escape");
    await key("x");
    expect(width()).toBe("0.508");
    await submit("As the net class says");
    // The pointer still lies over the track.
    expect(width()).toBe("0.8");
  });

  it("stays what it was while something is typed that is none", async () => {
    const { renderer, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([20, 25]);
    for (const typed of ["", "0", "wide"]) fill("Width", typed);
    await settle();
    expect(copper(renderer)[0]?.width).toBe(0.25);
  });
});

describe("the via tool", () => {
  it("puts one on what lies under the pointer, with its net", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await key("v");
    expect(openTool()).toEqual(["Via"]);
    mouse.move([13.1, 14.1], TRACK);
    await settle();
    expect(hint()).toBe("Click where the via goes. It joins LED.");
    expect(copper(renderer).map(({ from, width }) => [from, width])).toEqual([[[13, 14], 0.6], [[13, 14], 0.3]]);
    await mouse.click([13.1, 14.1]);
    expect(readable(sentBoardEdits(fake))).toEqual([
      lay([], [{ id: "#1", net: "LED", at: [13, 14], diameter: 0.6, hole: 0.3, from: "F.Cu", to: "B.Cu", rings: "all" }]),
    ]);
    expect(sentBoardLabels(fake)).toEqual(["Place via"]);
    expect(hint()).toBe("Copper leads through the board here already.");
    await mouse.click([13.1, 14.1]);
    expect(sentBoardEdits(fake)).toHaveLength(1);
  });

  it("is red where it has no room, and lays nothing there", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await key("v");
    await mouse.click([33, 13]);
    expect(copper(renderer).map(({ color }) => color)).toContainEqual(RED);
    expect(sentBoardEdits(fake)).toEqual([]);
  });
});

describe("T-BOARDUI-02: an agent in the middle", () => {
  it("deletes the board that a track is drawn on", async () => {
    const { fake, mouse } = await open();
    await mouse.click(PAD);
    mouse.move([20, 25]);
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(screen.queryByLabelText("Board Blinker board")).toBeNull();
  });
});
