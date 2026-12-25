import { screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ITEMS } from "../../../test/support/electronics";
import { sceneOf } from "../../../test/support/fakeFlatRenderer";
import { ADD_R3, asked, BOARD, holdBackScenes, PAGE, Pane, show, showLater } from "../../../test/support/flatPane";
import { changeAs, settle, settleBoard } from "../../../test/support/open";
import { IDS } from "../../dev/sample";
import type { Command } from "../contract";

const OTHER_PAGE = { ...PAGE, page: ITEMS.powerPage };

const RENAME_CIRCUIT: Command = { type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" };
const RENAME_BOARD: Command = { type: "rename_board", board: ITEMS.board, name: "Lamp board" };
const RENAME_PART: Command = { type: "rename_part", part: IDS.pin, name: "Pin" };

describe("following the project", () => {
  it("asks for what the renderer lacks, going by the marks it has", async () => {
    const { fake, renderer } = await show();
    fake.flatScenes.set(ITEMS.mainPage, sceneOf({ wires: "2", pins: "7" }));
    await changeAs(fake, "agent", [ADD_R3]);
    await changeAs(fake, "agent", [RENAME_CIRCUIT]);
    expect(asked(fake)).toEqual([
      { request: PAGE, known: {} },
      { request: PAGE, known: { picture: "1" } },
      { request: PAGE, known: { wires: "2", pins: "7" } },
    ]);
    expect(renderer.count("update")).toBe(3);
    expect(renderer.names().at(-1)).toBe("render");
  });

  it.each([
    ["a page", "a part", PAGE, RENAME_PART],
    ["a page", "the board", PAGE, RENAME_BOARD],
    ["a board", "the name of its circuit", BOARD, RENAME_CIRCUIT],
  ])("asks for nothing for %s after a change of %s", async (_, __, request, command) => {
    const { fake } = await show(request);
    await changeAs(fake, "agent", [command]);
    expect(asked(fake)).toEqual([{ request, known: {} }]);
  });

  it("asks for a board when its circuit gets a component, and again when its areas have caught up", async () => {
    const { fake } = await show(BOARD);
    fake.settlingTime = null;
    await changeAs(fake, "agent", [ADD_R3]);
    const [first, again] = [{ request: BOARD, known: {} }, { request: BOARD, known: { picture: "1" } }];
    expect(asked(fake)).toEqual([first, again]);
    await settleBoard(fake, ITEMS.board);
    expect(asked(fake)).toEqual([first, again, again]);
  });

  it("does not ask again for the same request in another object", async () => {
    const { fake, view } = await show(BOARD);
    view.rerender(<Pane request={structuredClone(BOARD)} />);
    await settle();
    expect(asked(fake)).toHaveLength(1);
  });

  it("asks for everything, once, when an update does not fit", async () => {
    const { fake, renderer } = await show();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    renderer.misfits = 1;
    await changeAs(fake, "agent", [ADD_R3]);
    expect(asked(fake).map(({ known }) => known)).toEqual([{}, { picture: "1" }, {}]);
    expect(renderer.marks()).toEqual({ picture: "1" });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(warn).toHaveBeenCalledTimes(1);
  });

  it("says so when that does not help, and is fine again after the next change", async () => {
    const { fake, renderer } = await show();
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
    renderer.misfits = 2;
    await changeAs(fake, "agent", [ADD_R3]);
    expect(screen.getByRole("alert").textContent).toBe("The page could not be refreshed. A piece is missing.");
    expect(asked(fake)).toHaveLength(3);

    await changeAs(fake, "agent", [RENAME_CIRCUIT]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says why the app refused", async () => {
    const { fake } = await show(BOARD);
    fake.refuse("flat_scene_changes", { code: "INTERNAL", message: "this could not be prepared for display" });
    await changeAs(fake, "agent", [ADD_R3]);
    expect(screen.getByRole("alert").textContent).toBe(
      "The board could not be refreshed. This could not be prepared for display.",
    );
  });

  it("drops the late answer for a page that is no longer open", async () => {
    const { fake, renderer, view, answer } = await showLater();
    fake.flatScenes.set(ITEMS.powerPage, sceneOf({ power: "1" }));
    view.rerender(<Pane request={OTHER_PAGE} />);
    await answer();
    expect(renderer.count("update")).toBe(0);
    await answer();
    expect(renderer.marks()).toEqual({ power: "1" });
    expect(asked(fake)).toEqual([
      { request: PAGE, known: {} },
      { request: OTHER_PAGE, known: {} },
    ]);
  });

  it("drops it as well when the user has come back to the page meanwhile", async () => {
    const { fake, renderer, view } = await show();
    const answer = holdBackScenes(fake);
    await changeAs(fake, "agent", [ADD_R3]);
    view.rerender(<Pane request={OTHER_PAGE} />);
    view.rerender(<Pane request={PAGE} />);
    await answer();
    expect(renderer.count("update")).toBe(1);
    await answer();
    expect(renderer.count("update")).toBe(2);
    expect(asked(fake).map(({ known }) => known)).toEqual([{}, { picture: "1" }, {}]);
  });

  it("asks only once more for all that changes while an answer is missing", async () => {
    const { fake } = await show();
    const answer = holdBackScenes(fake);
    for (const name of ["Lamp", "Torch", "Beacon"]) await changeAs(fake, "agent", [{ ...RENAME_CIRCUIT, name }]);
    expect(asked(fake)).toHaveLength(2);
    await answer();
    await answer();
    expect(asked(fake)).toHaveLength(3);
  });

  it("leaves a freed renderer alone when the answer comes after the view is gone", async () => {
    const { fake, renderer, view } = await show();
    const answer = holdBackScenes(fake);
    await changeAs(fake, "agent", [ADD_R3]);
    view.unmount();
    await answer();
    expect(renderer.isFree).toBe(true);
    expect(renderer.count("update")).toBe(1);
  });
});
