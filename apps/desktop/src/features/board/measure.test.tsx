import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { guides, openBoard } from "../../../test/support/boardPage";
import { openTool, shownWords } from "../../../test/support/circuitPage";
import { ITEMS } from "../../../test/support/electronics";
import { submit } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import type { Project } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { copperOn, newArea } from "./model/areas";
import { chooseGrid } from "./model/grid";

const BEGIN = "Click where the distance begins. With Shift, that is exactly where the pointer is.";
/** Spaces at which no line breaks are written like others here. */
const plain = (text: string | null | undefined) => text?.replaceAll("\u00a0", " ");
const hint = () => plain(document.querySelector(".fl-hint")?.textContent);

/** An area on the back, and the circle on a layer that can be seen. */
const withMore = ({ boards }: Project): void => {
  const corners: Vec2[] = [
    [30, 5],
    [40, 5],
    [40, 15],
  ];
  boards[0]?.areas.push(newArea(copperOn("GND"), "B.Cu", corners));
  for (const { drawing } of boards[0]?.drawings ?? []) drawing.layer = "F.SilkS";
};

/** Has begun at the corner of the board, so that the distances are the coordinates of the other end. */
async function openAtCorner() {
  const opened = await openBoard(withMore);
  await submit("Measure");
  await opened.mouse.click([0.6, 0.4]);
  return opened;
}

const across = (to: Vec2) => `: ${to[0]} mm across and ${to[1]} mm up.`;

describe("T-BOARDUI-42: measuring on the board", () => {
  it("tells the distance between two clicks, how far across and up, and saves nothing", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await submit("Measure");
    expect([openTool(), hint()]).toEqual([["Measure"], BEGIN]);
    // Near the first pad of R1 and near the via.
    await mouse.click([9.4, 20.2]);
    mouse.move([19.8, 10.4]);
    expect(shownWords().map(plain)).toEqual(["14.719 mm"]);
    expect(guides(renderer)[0]).toEqual([[9.2, 20], [20, 10]]);
    expect(hint()).toBe("14.719 mm: 10.8 mm across and 10 mm down.");

    await mouse.click([19.8, 10.4]);
    mouse.move([40, 25]);
    expect(guides(renderer)[0]).toEqual([[9.2, 20], [20, 10]]);
    expect(hint()).toBe("14.719 mm: 10.8 mm across and 10 mm down. The next click begins anew.");
    await mouse.click([40, 25]);
    mouse.move([40, 20]);
    expect(hint()).toBe("5 mm: 0 mm across and 5 mm down.");
    expect(fake.applied).toEqual([]);
  });

  it.each<[string, Vec2, Vec2]>([
    ["a pad", [9.4, 20.2], [9.2, 20]],
    ["a via", [19.8, 10.4], [20, 10]],
    ["the end of a track", [13.2, 14.2], [13, 14]],
    ["the middle of a track", [11.4, 12.2], [11.5, 12]],
    ["the corner of an area", [40.4, 4.8], [40, 5]],
    ["the middle of a side of an area", [35.2, 5.2], [35, 5]],
    ["the middle of a circle", [5.2, 5.4], [5, 5]],
    ["a corner of the edge", [49.6, 29.8], [50, 30]],
    ["the middle of a side of the edge", [25.2, 0.4], [25, 0]],
    ["the middle of the board", [25.2, 15.2], [25, 15]],
  ])("catches %s", async (_, near, place) => {
    const { mouse } = await openAtCorner();
    mouse.move(near);
    expect(hint()).toContain(across(place));
  });

  it("goes by the grid where nothing is near, and with Shift exactly by the pointer", async () => {
    const { mouse } = await openAtCorner();
    act(() => chooseGrid(ITEMS.board, 2.54));
    mouse.move([31, 18]);
    expect(hint()).toContain(across([30.48, 17.78]));
    await mouse.click([31, 18], undefined, { shiftKey: true });
    expect(hint()).toContain(across([31, 18]));
    await mouse.click([0.6, 0.4]);
    await mouse.click([19.8, 10.4], undefined, { shiftKey: true });
    expect(hint()).toContain(across([19.8, 10.4]));
  });

  it("catches nothing that is hidden", async () => {
    const { mouse } = await openAtCorner();
    fireEvent.click(screen.getByLabelText("Show Front copper"));
    await settle();
    mouse.move([13.2, 14.2]);
    expect(hint()).toContain(across([13.2, 14.2]));
    mouse.move([19.8, 10.4]);
    expect(hint()).toContain(across([20, 10]));
  });

  it("takes the first click back with Escape, and leaves with the next one", async () => {
    const { mouse } = await openBoard();
    await key("M", { ctrlKey: true, shiftKey: true });
    await mouse.click([9.4, 20.2]);
    await key("Escape");
    expect([openTool(), hint(), shownWords()]).toEqual([["Measure"], BEGIN, []]);
    await key("Escape");
    expect(openTool()).toEqual(["Select"]);
  });
});
