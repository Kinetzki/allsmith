import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  ASSEMBLY,
  COIL,
  DELETE_BOARD,
  heightOf,
  ON_BOARD,
  PLACE,
  REMOVE_EDGE,
  REMOVE_PLACE,
  TAKE_R1_OFF,
  withBoardInAssembly,
} from "../../../test/support/boardInAssembly";
import { ITEMS } from "../../../test/support/electronics";
import { holdBack } from "../../../test/support/form";
import { changeAs, openSample, settle } from "../../../test/support/open";
import { showPane } from "../../../test/support/viewportPane";
import { id, IDS } from "../../dev/sample";
import type { Command } from "../../shared/contract";
import { USUAL_COPPER } from "../../shared/model/copper";
import { requestPicks, selectComponent, selection } from "../../shared/state/selection";

const PLATE = `${PLACE}/${ITEMS.board}:0`;
const R1 = { instance: PLACE, item: ON_BOARD.r1 };
const bodyOf = (item: string, index = 0) => `${PLACE}/${item}:${index}`;

async function show() {
  const fake = await openSample(withBoardInAssembly);
  const { renderer, pane } = await showPane(ASSEMBLY);
  const click = async (body: string | undefined, kind: "face" | "edge" = "face", index = 1) => {
    renderer.under = body === undefined ? undefined : { body, kind, index };
    fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerUp(pane, { button: 0, clientX: 100, clientY: 100 });
    await settle();
  };
  const lit = () => new Set((renderer.last("setHighlight")?.[1] as { body: string }[]).map(({ body }) => body));
  return { fake, renderer, pane, click, lit };
}

describe("T-VIEW-04 components on a board in an assembly", () => {
  it("T-VIEW-04 lights up a component as a whole, but only a face of the plate", async () => {
    const { renderer, pane, click } = await show();
    const whole = { body: bodyOf(ON_BOARD.r1), kind: "body", index: 0 };
    await click(whole.body);
    expect(renderer.last("setHighlight")?.[1]).toEqual([whole]);
    fireEvent.pointerMove(pane, { clientX: 101, clientY: 100 });
    await settle();
    expect(renderer.last("setHighlight")?.[0]).toEqual(whole);
    const face = { body: PLATE, kind: "face", index: 1 } as const;
    renderer.under = face;
    fireEvent.pointerMove(pane, { clientX: 102, clientY: 100 });
    await settle();
    expect(renderer.last("setHighlight")?.[0]).toEqual(face);
  });

  it.each(["face", "edge"] as const)("T-VIEW-04 selects a component as a whole at a click on a %s", async (kind) => {
    const { click, lit } = await show();
    await click(bodyOf(ON_BOARD.r1), kind);
    expect(selection.get()).toMatchObject({ component: R1, shapes: [], feature: null });
    expect(lit()).toEqual(new Set([bodyOf(ON_BOARD.r1)]));
  });

  it("T-VIEW-04 selects a loose footprint as well", async () => {
    const { click } = await show();
    await click(bodyOf(ON_BOARD.h1));
    expect(selection.get().component).toEqual({ instance: PLACE, item: ON_BOARD.h1 });
  });

  it("T-VIEW-04 takes a click on the plate like one on a part", async () => {
    const { click, lit } = await show();
    await click(bodyOf(ON_BOARD.r1));
    await click(PLATE);
    const { component, shapes } = selection.get();
    expect(component).toBeNull();
    expect(shapes).toMatchObject([{ instance: PLACE, member: { board: ITEMS.board }, kind: "face", index: 1 }]);
    expect(lit()).toEqual(new Set([PLATE]));
    await click(bodyOf(ON_BOARD.r1));
    expect(selection.get().shapes).toEqual([]);
  });

  it("T-VIEW-04 clears the selection at a click beside everything", async () => {
    const { click } = await show();
    await click(bodyOf(ON_BOARD.r1));
    await click(undefined);
    expect(selection.get().component).toBeNull();
  });

  it("T-VIEW-04 lights up a component that was selected in a list, and again after each new picture", async () => {
    const { fake, renderer, lit } = await show();
    act(() => selectComponent({ instance: PLACE, item: ON_BOARD.l1 }));
    expect(lit()).toEqual(new Set([bodyOf(ON_BOARD.l1)]));
    await changeAs(fake, "agent", [heightOf(COIL, 4)]);
    const names = renderer.names();
    expect(names.lastIndexOf("setHighlight")).toBeGreaterThan(names.lastIndexOf("updateBodies"));
    expect(lit()).toEqual(new Set([bodyOf(ON_BOARD.l1)]));
  });

  it("T-VIEW-04 offers no components while a shape is picked for a joint, but the plate", async () => {
    const { renderer, pane, click } = await show();
    const onPick = vi.fn();
    act(() => requestPicks({ owner: "joint", accepts: ["face"], prompt: "Pick", chosen: [], onPick }));
    await click(bodyOf(ON_BOARD.r1));
    expect(onPick).not.toHaveBeenCalled();
    expect(selection.get().component).toBeNull();
    fireEvent.pointerMove(pane, { clientX: 101, clientY: 101 });
    await settle();
    expect(renderer.last("setHighlight")?.[0]).toBeUndefined();
    await click(PLATE);
    expect(onPick).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ instance: PLACE, sceneBody: PLATE }));
  });

  it.each<[string, Command]>([
    ["the board", DELETE_BOARD],
    ["its edge", REMOVE_EDGE],
    ["its place", REMOVE_PLACE],
    ["the component", TAKE_R1_OFF],
  ])("T-VIEW-04 lets go of a component when %s is gone", async (_, command) => {
    const { fake, click } = await show();
    await click(bodyOf(ON_BOARD.r1));
    await changeAs(fake, "agent", [command]);
    expect(selection.get().component).toBeNull();
  });
});

describe("T-VIEW-04 boards that come and go", () => {
  it("T-VIEW-04 asks for no faces of a board without a body, so that nothing fails", async () => {
    const { fake } = await show();
    await changeAs(fake, "agent", [REMOVE_EDGE]);
    await changeAs(fake, "agent", [heightOf(COIL, 4)]);
    expect(screen.queryByRole("alert")).toBeNull();
    const asked = fake.calls.filter(({ command }) => command === "query_topology").map(({ args }) => args.of);
    expect(asked.filter((of) => JSON.stringify(of).includes(ITEMS.board))).toHaveLength(1);
  });

  it("T-VIEW-04 follows a change of the board itself", async () => {
    const { fake, renderer } = await show();
    const before = renderer.count("updateBodies");
    await changeAs(fake, "user", [
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "set_layers", copper_layers: 2, thickness: 0.8, copper_thickness: USUAL_COPPER }] },
    ]);
    expect(renderer.count("updateBodies")).toBe(before + 1);
  });

  it("T-VIEW-30 reads the scene again when copper areas have caught up, but not the faces of the plate", async () => {
    const { fake } = await show();
    const asked = () => [fake.count("scene_changes"), fake.count("query_topology")];
    const [scenes = 0, faces] = asked();
    const catchUp = async (revision: number, board: string) => {
      await act(() => fake.emit({ type: "settled", revision, board }));
      await settle();
    };
    await catchUp(fake.revision, ITEMS.board);
    expect(asked()).toEqual([scenes + 1, faces]);
    await catchUp(fake.revision - 1, ITEMS.board);
    expect(asked()).toEqual([scenes + 2, faces]);
    await catchUp(fake.revision, id(599));
    expect(asked()).toEqual([scenes + 2, faces]);
  });

  it("T-VIEW-30 reads the faces of a changed part again when a board has caught up before the window has read the change", async () => {
    const { fake } = await show();
    const readsOf = (member: string) =>
      fake.calls.filter(({ command, args }) => command === "query_topology" && JSON.stringify(args.of).includes(member)).length;
    const before = readsOf(IDS.bracket);
    const answer = holdBack(fake, "query_snapshot", (args) => fake.usual("query_snapshot", args));
    fake.change("agent", [
      { type: "rename_part", part: IDS.bracket, name: "Lid" },
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "set_layers", copper_layers: 2, thickness: 0.8, copper_thickness: USUAL_COPPER }] },
    ]);
    await act(() => fake.emit({ type: "settled", revision: fake.revision, board: ITEMS.board }));
    await answer();
    expect(readsOf(IDS.bracket)).toBe(before + 1);
  });

  it("T-VIEW-04 reads the scene again when 3D shapes were loaded, but only for its own boards", async () => {
    const { fake, renderer } = await show();
    const asked = () => fake.count("scene_changes");
    fake.loading.add(ITEMS.resistorFootprint);
    const before = asked();
    await act(() => fake.emit({ type: "shapes_loaded", boards: [IDS.joint] }));
    await settle();
    expect(asked()).toBe(before);
    await act(() => fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] }));
    await settle();
    expect(asked()).toBe(before + 1);
    expect(renderer.count("updateBodies")).toBe(1);
    // The project is the same, so nothing else has to be read again.
    expect(fake.count("query_topology")).toBe(3);
  });

  it("T-VIEW-04 has one request on its way at most, and asks for the latest state at the end", async () => {
    const { fake } = await show();
    const before = fake.count("scene_changes");
    await act(async () => {
      for (let count = 0; count < 6; count += 1) void fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] });
      await Promise.resolve();
    });
    await settle();
    await settle();
    expect(fake.count("scene_changes")).toBe(before + 2);
  });
});
