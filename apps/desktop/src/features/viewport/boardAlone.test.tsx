import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { COIL, DELETE_BOARD, heightOf, ON_BOARD, REMOVE_EDGE, TAKE_R1_OFF, withBoard } from "../../../test/support/boardInAssembly";
import { BOARD, electronics, ITEMS } from "../../../test/support/electronics";
import type { FakeRenderer } from "../../../test/support/fakeRenderer";
import { holdBack } from "../../../test/support/form";
import { litIn } from "../../../test/support/inSpace";
import { changeAs, openSample, settle, settleBoard } from "../../../test/support/open";
import { showPane } from "../../../test/support/viewportPane";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id, IDS } from "../../dev/sample";
import type { Command, SceneHeader } from "../../shared/contract";
import { USUAL_COPPER } from "../../shared/model/copper";
import { itemSelection } from "../../shared/state/itemSelection";
import { selection } from "../../shared/state/selection";

const THINNER: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [{ type: "set_layers", copper_layers: 2, thickness: 0.8, copper_thickness: USUAL_COPPER }],
};
const RENAME_PIN: Command = { type: "rename_part", part: IDS.pin, name: "Pin" };

const SET_EDGE: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [{ type: "set_outline", outline: electronics().boards[0]!.outline }],
};

async function show(prepare = withBoard, before: (fake: FakeBackend) => void = () => undefined) {
  const fake = await openSample(prepare);
  before(fake);
  const { renderer, pane } = await showPane(BOARD);
  const at = { button: 0, clientX: 100, clientY: 100 };
  const pointAt = (body: string | undefined) => {
    renderer.under = body === undefined ? undefined : { body, kind: "face", index: 1 };
  };
  const click = async (body: string | undefined, init: object = {}) => {
    pointAt(body);
    fireEvent.pointerDown(pane, at);
    fireEvent.pointerUp(pane, { ...at, ...init });
    await settle();
  };
  return { fake, renderer, pane, asked: () => fake.count("scene_changes"), pointAt, click, lit: () => litIn(renderer) };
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
    const { fake, renderer, asked } = await show(withBoard, (fake) => {
      // When its copper areas catch up, it is asked for once more (T-VIEW-30).
      fake.settlingTime = null;
    });
    await change(fake);
    expect(asked()).toBe(2);
    expect(pictures(renderer)).toEqual(["setScene", "updateBodies"]);
    expect(moves(renderer)).toEqual([1, 0, 0, 0, 0, 0]);
  });

  it.each<[string, (fake: FakeBackend) => Promise<void>]>([
    ["a change of something else", (fake) => changeAs(fake, "user", [RENAME_PIN])],
    ["3D shapes of another board", loaded(id(599))],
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

describe("T-VIEW-30 copper areas that have caught up", () => {
  const catchUp = async (fake: FakeBackend, board: string) => {
    await act(() => fake.emit({ type: "settled", revision: fake.revision, board }));
    await settle();
  };

  it("T-VIEW-30 are drawn once more, and the camera stays", async () => {
    const { fake, renderer, asked } = await show();
    await catchUp(fake, ITEMS.board);
    expect(asked()).toBe(2);
    expect(moves(renderer)).toEqual([1, 0, 0, 0, 0, 0]);
    expect(fake.count("query_topology")).toBe(0);
  });

  it("T-VIEW-30 follow each change of the board", async () => {
    const { fake, asked } = await show();
    await changeAs(fake, "user", [THINNER]);
    await settleBoard(fake, ITEMS.board);
    expect(asked()).toBe(3);
  });

  it("T-VIEW-30 of another board are of no concern", async () => {
    const { fake, asked } = await show();
    await catchUp(fake, id(599));
    expect(asked()).toBe(1);
  });
});

const PLATE = `${ITEMS.board}:0`;
const bodyOf = (item: string, index = 0) => `${item}:${index}`;
const selected = () => itemSelection.get().selected;

/** The same answer in which a component has a second body, as one with two 3D shapes has. */
function withSecondBody(answer: ArrayBuffer, item: string): ArrayBuffer {
  const length = new DataView(answer).getUint32(0, true);
  const header = JSON.parse(new TextDecoder().decode(new Uint8Array(answer, 4, length))) as SceneHeader;
  header.bodies.push({ id: bodyOf(item, 1), hash: "another" });
  const text = new TextEncoder().encode(JSON.stringify(header));
  const whole = new Uint8Array(4 + text.length + answer.byteLength - 4 - length);
  new DataView(whole.buffer).setUint32(0, text.length, true);
  whole.set(text, 4);
  whole.set(new Uint8Array(answer, 4 + length), 4 + text.length);
  return whole.buffer;
}

describe("T-VIEW-26 clicks on a board by itself", () => {
  it.each([
    ["on the front", ON_BOARD.r1],
    ["on the back", ON_BOARD.l2],
    ["that belongs to no component", ON_BOARD.h1],
  ])("T-VIEW-26 selects something %s as in 2D, and lights it as a whole", async (_, item) => {
    const { click, lit } = await show();
    await click(bodyOf(item));
    expect([selected(), lit()]).toEqual([[item], [bodyOf(item)]]);
    // That is for assemblies.
    expect(selection.get()).toMatchObject({ component: null, shapes: [] });
  });

  it("T-VIEW-26 lights all bodies of a component, whichever is clicked", async () => {
    const { click, lit } = await show(withBoard, (fake) =>
      fake.on("scene_changes", (args) => withSecondBody(fake.usual("scene_changes", args) as ArrayBuffer, ON_BOARD.r1)),
    );
    await click(bodyOf(ON_BOARD.r1, 1));
    expect([selected(), lit()]).toEqual([[ON_BOARD.r1], [bodyOf(ON_BOARD.r1), bodyOf(ON_BOARD.r1, 1)]]);
  });

  it.each(["ctrlKey", "shiftKey", "metaKey"])("T-VIEW-26 adds to the selection and takes from it with %s", async (key) => {
    const { click, lit } = await show();
    await click(bodyOf(ON_BOARD.r1));
    await click(bodyOf(ON_BOARD.j1), { [key]: true });
    expect([selected(), lit()]).toEqual([
      [ON_BOARD.r1, ON_BOARD.j1],
      [bodyOf(ON_BOARD.r1), bodyOf(ON_BOARD.j1)],
    ]);
    await click(PLATE, { [key]: true });
    await click(bodyOf(ON_BOARD.r1), { [key]: true });
    expect(selected()).toEqual([ON_BOARD.j1]);
  });

  it.each([
    ["the plate", PLATE],
    ["nothing", undefined],
  ])("T-VIEW-26 clears the selection at a click on %s", async (_, body) => {
    const { click, lit } = await show();
    await click(bodyOf(ON_BOARD.r1));
    await click(body);
    expect([selected(), lit()]).toEqual([[], []]);
  });

  it("T-VIEW-26 lights what a click would select while the pointer is over it, and never the plate", async () => {
    const { renderer, pane, pointAt } = await show();
    const hovered = async (body: string | undefined) => {
      pointAt(body);
      fireEvent.pointerMove(pane, { clientX: 101, clientY: 100 });
      await settle();
      return renderer.last("setHighlight")?.[0];
    };
    expect(await hovered(bodyOf(ON_BOARD.j1))).toEqual({ body: bodyOf(ON_BOARD.j1), kind: "body", index: 0 });
    expect(await hovered(PLATE)).toBeUndefined();
    await hovered(bodyOf(ON_BOARD.j1));
    fireEvent.pointerLeave(pane);
    await settle();
    expect(renderer.last("setHighlight")?.[0]).toBeUndefined();
  });

  it("T-VIEW-26 does not select a component that was deleted before its picture went", async () => {
    const { fake, click } = await show();
    holdBack(fake, "scene_changes", (args) => fake.usual("scene_changes", args));
    await changeAs(fake, "agent", [TAKE_R1_OFF]);
    await click(bodyOf(ON_BOARD.r1));
    expect(selected()).toEqual([]);
  });

  it("T-VIEW-26 selects nothing after a drag, which turns the board", async () => {
    const { renderer, pane, pointAt } = await show();
    pointAt(bodyOf(ON_BOARD.r1));
    fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(pane, { clientX: 130, clientY: 110 });
    fireEvent.pointerUp(pane, { button: 0, clientX: 130, clientY: 110 });
    await settle();
    expect(renderer.last("orbit")).toEqual([30, 10]);
    expect(selected()).toEqual([]);
  });

  it("T-VIEW-26 lights the selection again after every new picture", async () => {
    const { fake, renderer, click, lit } = await show();
    await click(bodyOf(ON_BOARD.l1));
    await changeAs(fake, "agent", [heightOf(COIL, 4)]);
    const names = renderer.names();
    expect(names.lastIndexOf("setHighlight")).toBeGreaterThan(names.lastIndexOf("updateBodies"));
    expect(lit()).toEqual([bodyOf(ON_BOARD.l1)]);
  });
});

describe("T-VIEW-29 a board without a body", () => {
  it("T-VIEW-29 says why, until it has an edge, and then frames it", async () => {
    const { fake, renderer } = await show((project) => {
      withBoard(project);
      project.boards[0]!.outline = { type: "none" };
    });
    expect(screen.getByText("The board has no edge yet.")).toBeDefined();
    const framed = renderer.count("fit");
    await changeAs(fake, "user", [SET_EDGE]);
    expect(screen.queryByText(/no edge/)).toBeNull();
    expect(renderer.count("fit")).toBe(framed + 1);
    const names = renderer.names();
    expect(names.lastIndexOf("fit")).toBeGreaterThan(names.lastIndexOf("updateBodies"));
  });

  it("T-VIEW-29 says so when the edge is lost while the board is shown", async () => {
    const { fake, renderer } = await show();
    expect(screen.queryByText(/no edge/)).toBeNull();
    await changeAs(fake, "agent", [REMOVE_EDGE]);
    expect(screen.getByText("The board has no edge yet.")).toBeDefined();
    expect(renderer.count("removeBody")).toBe(6);
    // It is seen as a whole again when it is back, because nobody knows what was looked at.
    await changeAs(fake, "agent", [SET_EDGE]);
    expect(renderer.count("fit")).toBe(2);
  });

  it("T-VIEW-29 gives the reason of the app when it is another one", async () => {
    const { fake } = await show((project) => {
      withBoard(project);
      project.boards[0]!.outline = { type: "sketch", part: IDS.bracket, sketch: id(598) };
    });
    expect(fake.count("scene_changes")).toBe(1);
    expect(screen.getByText("The board has no outline: its sketch was deleted.")).toBeDefined();
  });
});
