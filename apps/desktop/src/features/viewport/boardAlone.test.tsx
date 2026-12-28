import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { COIL, DELETE_BOARD, heightOf, TAKE_R1_OFF, withBoard } from "../../../test/support/boardInAssembly";
import { BOARD, ITEMS } from "../../../test/support/electronics";
import type { FakeRenderer } from "../../../test/support/fakeRenderer";
import { holdBack } from "../../../test/support/form";
import { changeAs, openSample, settle, settleBoard } from "../../../test/support/open";
import { showPane } from "../../../test/support/viewportPane";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id, IDS } from "../../dev/sample";
import type { Command } from "../../shared/contract";

const THINNER: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [{ type: "set_layers", copper_layers: 2, thickness: 0.8 }],
};
const RENAME_PIN: Command = { type: "rename_part", part: IDS.pin, name: "Pin" };

async function show() {
  const fake = await openSample(withBoard);
  const { renderer } = await showPane(BOARD);
  return { fake, renderer, asked: () => fake.count("scene_changes") };
}

const loaded = (board: string) => async (fake: FakeBackend) => {
  fake.loading.add(ITEMS.resistorFootprint);
  await act(() => fake.emit({ type: "shapes_loaded", boards: [board] }));
  await settle();
};

/** How often the camera was moved, first by framing everything. */
const moves = (renderer: FakeRenderer) =>
  ["fit", "orbit", "pan", "zoom", "setStandardView", "lookAtPlane"].map((name) => renderer.count(name));

/** What was done to the bodies in the picture, one after the other. */
const pictures = (renderer: FakeRenderer) =>
  renderer.names().filter((name) => ["setScene", "updateBodies", "removeBody"].includes(name));

describe("T-VIEW-25 a board by itself", () => {
  it("T-VIEW-25 is drawn and framed from where every new view looks", async () => {
    const { fake, renderer, asked } = await show();
    expect(asked()).toBe(1);
    expect(fake.calls.find(({ command }) => command === "scene_changes")?.args).toEqual({ model: BOARD, known: {}, exploded: false });
    expect(pictures(renderer)).toEqual(["setScene"]);
    expect(moves(renderer)).toEqual([1, 0, 0, 0, 0, 0]);
    expect(renderer.names().at(-1)).toBe("render");
  });

  it.each<[string, (fake: FakeBackend) => Promise<void>]>([
    ["the board", (fake) => changeAs(fake, "user", [THINNER])],
    ["a footprint on it", (fake) => changeAs(fake, "agent", [heightOf(COIL, 4)])],
    ["its 3D shapes", loaded(ITEMS.board)],
  ])("T-VIEW-25 follows a change of %s, and the camera stays", async (_, change) => {
    const { fake, renderer, asked } = await show();
    await change(fake);
    expect(asked()).toBe(2);
    expect(pictures(renderer)).toEqual(["setScene", "updateBodies"]);
    expect(moves(renderer)).toEqual([1, 0, 0, 0, 0, 0]);
  });

  it.each<[string, (fake: FakeBackend) => Promise<void>]>([
    ["a change of something else", (fake) => changeAs(fake, "user", [RENAME_PIN])],
    ["3D shapes of another board", loaded(id(599))],
    ["the check of the board", (fake) => settleBoard(fake, ITEMS.board)],
  ])("T-VIEW-25 asks for nothing after %s", async (_, happen) => {
    const { fake, asked } = await show();
    await happen(fake);
    expect(asked()).toBe(1);
    // Nothing of it can be picked, so nobody needs to know its faces.
    expect(fake.count("query_topology")).toBe(0);
  });

  it("T-VIEW-25 ends at the latest state when changes come faster than the answers", async () => {
    const { fake, renderer, asked } = await show();
    const answer = holdBack(fake, "scene_changes", (args) => fake.usual("scene_changes", args));
    await changeAs(fake, "user", [THINNER]);
    await changeAs(fake, "agent", [heightOf(COIL, 4)]);
    await changeAs(fake, "agent", [TAKE_R1_OFF]);
    expect(asked()).toBe(2);
    expect(pictures(renderer)).toEqual(["setScene"]);
    await answer();
    expect(asked()).toBe(3);
    await answer();
    expect(renderer.calls.filter(({ name }) => name === "removeBody").map(({ args }) => args)).toEqual([
      [`component:${ITEMS.r1}:0`],
    ]);
    expect(asked()).toBe(3);
  });

  it("T-VIEW-25 keeps the last picture and says why when a question fails", async () => {
    const { fake, renderer } = await show();
    fake.refuse("scene_changes", { code: "KERNEL_CRASH", message: "the geometry kernel stopped" });
    await changeAs(fake, "user", [THINNER]);
    expect(screen.getByRole("alert").textContent).toContain("The geometry kernel stopped.");
    expect(pictures(renderer)).toEqual(["setScene"]);
    fake.off("scene_changes");
    await changeAs(fake, "user", [heightOf(COIL, 4)]);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(pictures(renderer)).toEqual(["setScene", "updateBodies"]);
  });

  it("T-VIEW-25 keeps the last picture when the board is deleted before its pane shows something else", async () => {
    const { fake, renderer } = await show();
    await changeAs(fake, "agent", [DELETE_BOARD]);
    expect(pictures(renderer)).toEqual(["setScene"]);
  });
});
