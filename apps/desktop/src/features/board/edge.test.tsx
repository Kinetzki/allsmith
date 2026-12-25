import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { guides, openBoard, sentBoardEdits, sentBoardLabels, shownBoard, withoutEdge } from "../../../test/support/boardPage";
import { openTool } from "../../../test/support/circuitPage";
import { ITEMS } from "../../../test/support/electronics";
import { press, submit } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";
import { changeAs, settle } from "../../../test/support/open";

const hint = () => document.querySelector(".fl-hint")?.textContent;
const note = () => screen.queryByRole("alert")?.textContent;

/** Goes the way of a user who has just made a board without an edge. */
async function startDrawing() {
  const opened = await openBoard(withoutEdge);
  press("Set the edge…");
  await submit("Draw the edge");
  return opened;
}

describe("T-BOARDUI-04: drawing the edge of a board", () => {
  it("sets corner after corner on the grid, and is done with a click on the first one", async () => {
    const { fake, renderer, mouse } = await startDrawing();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(openTool()).toEqual([]);
    expect(hint()).toBe("Click the corners of the board, one after the other.");
    await mouse.click([0.04, 0]);
    await mouse.click([40, 0.03]);
    await mouse.click([40, 30]);
    expect(guides(renderer).slice(0, 2)).toEqual([[[0, 0], [40, 0]], [[40, 0], [40, 30]]]);
    await mouse.click([0.5, 0.5]);
    await settle();
    const outline = { type: "own", shapes: [{ type: "polygon", points: [[0, 0], [40, 0], [40, 30]] }] };
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_outline", outline }]]);
    expect(sentBoardLabels(fake)).toEqual(["Draw the edge"]);
    expect(openTool()).toEqual(["Select"]);
    expect(hint()).toBeUndefined();
  });

  it("keeps lines straight with Shift, and goes back with Escape until the tool is put away", async () => {
    const { renderer, mouse } = await startDrawing();
    await mouse.click([0, 0]);
    await mouse.click([20, 1], undefined, { shiftKey: true });
    mouse.move([20, 10]);
    expect(guides(renderer).slice(0, 2)).toEqual([[[0, 0], [20, 0]], [[20, 0], [20, 10]]]);
    await key("Escape");
    expect(guides(renderer)[0]).toEqual([[0, 0], [20, 10]]);
    await key("Escape");
    expect(openTool()).toEqual([]);
    await key("Escape");
    expect(openTool()).toEqual(["Select"]);
  });

  it("gives the corners back when the edge is refused", async () => {
    const { mouse } = await startDrawing();
    for (const x of [0, 10, 20]) await mouse.click([x, 0]);
    await key("Enter");
    await settle();
    expect(note()).toContain("has no surface");
    expect(openTool()).toEqual([]);
    expect(hint()).toMatch(/^Click the first corner/);
    expect(shownBoard().outline).toEqual({ type: "none" });
  });

  it("ends when an agent deletes the board", async () => {
    const { fake, mouse } = await startDrawing();
    await mouse.click([0, 0]);
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(screen.queryByRole("application")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
