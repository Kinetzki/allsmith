import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { start } from "../../test/support/app";
import { ON_BOARD, PLACE, withBoardInAssembly } from "../../test/support/boardInAssembly";
import { ITEMS } from "../../test/support/electronics";
import { enter } from "../../test/support/details";
import { press, submit } from "../../test/support/form";
import { lendSpaces, litIn } from "../../test/support/inSpace";
import { changeAs, settle } from "../../test/support/open";
import { IDS } from "../dev/sample";
import type { InterferenceReport, TooClose } from "../shared/contract";
import { openDocument } from "../shared/state/workspace";

const { bracketInstance: BRACKET, pinInstance: PIN } = IDS;
const [PLATE_BODY, PIN_BODY] = [`${BRACKET}/${IDS.plate}:0`, `${PIN}/${IDS.pinBody}:0`];
const J1 = `${PLACE}/${ON_BOARD.j1}:`;

const between = (a: string, b: string): TooClose => ({
  a,
  a_component: null,
  b,
  b_component: null,
  distance: 0.25,
  points: [[0, 0, 0], [0, 0, 0.25]],
});

const FOUND: InterferenceReport = {
  overlaps: [],
  too_close: [
    { ...between(PIN, PLACE), b_component: { item: ON_BOARD.j1, reference: "J1" } },
    between(BRACKET, PLACE),
    between(BRACKET, PIN),
  ],
  unknown_heights: [],
  uncertain_heights: [],
  boxes: [],
  without_body: {},
};

async function open() {
  const renderers = lendSpaces();
  const fake = await start({ prepare: withBoardInAssembly });
  fake.on("query_interference", () => FOUND);
  act(() => openDocument({ type: "assembly", id: IDS.assembly }));
  await settle();
  await settle();
  await submit("Interference");
  await enter("Also list parts closer than", "0.5");
  return { fake, renderer: renderers.find(({ isFree }) => !isFree)! };
}

describe("T-PANEL-71 a pair that is too close", () => {
  it("T-PANEL-71 lights up in the picture, with only the plate of a board that is meant itself", async () => {
    const { renderer } = await open();
    press("J1 on Blinker board and Pin block 1");
    expect(litIn(renderer)).toEqual([`${J1}0`, PIN_BODY]);
    press("Bracket plate 1 and Blinker board");
    expect(litIn(renderer)).toEqual([PLATE_BODY, `${PLACE}/${ITEMS.board}:0`]);
    press("Bracket plate 1 and Pin block 1");
    expect(litIn(renderer)).toEqual([PLATE_BODY, PIN_BODY]);
  });

  it("T-PANEL-71 can be hidden or shown alone", async () => {
    const { renderer } = await open();
    press("J1 on Blinker board and Pin block 1");
    fireEvent.keyDown(window, { key: "h" });
    expect(renderer.last("setHidden")?.[0]).toEqual([J1, `${PIN}/`]);
    expect(litIn(renderer)).toEqual([]);
    press("Bracket plate 1 and Pin block 1");
    fireEvent.keyDown(window, { key: "i" });
    expect(renderer.last("setHidden")?.[0]).toEqual([`${PLACE}/`]);
  });

  it("T-PANEL-71 is forgotten when one of both is gone, or something else is selected", async () => {
    const { fake, renderer } = await open();
    const marked = () => screen.getByRole("button", { name: /^J1 on/ }).getAttribute("aria-current");
    press("J1 on Blinker board and Pin block 1");
    expect(marked()).toBe("true");
    await changeAs(fake, "agent", [{ type: "delete_instance", assembly: IDS.assembly, instance: PIN }]);
    expect([marked(), litIn(renderer)]).toEqual(["false", [`${J1}0`]]);
    press("Bracket plate 1 and Blinker board");
    renderer.under = { body: PLATE_BODY, kind: "face", index: 1 };
    const picture = screen.getByRole("application", { name: "3D view" });
    fireEvent.pointerDown(picture, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerUp(picture, { button: 0, clientX: 100, clientY: 100 });
    await settle();
    expect(litIn(renderer)).toEqual([]);
    expect(renderer.last("setHighlight")?.[1]).toEqual([{ body: PLATE_BODY, kind: "face", index: 1 }]);
  });
});
