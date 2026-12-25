import { describe, expect, it } from "vitest";

import { ITEMS } from "../../../../test/support/electronics";
import { Handling, spot } from "../../../../test/support/handling";
import type { Vec2 } from "../../../shared/geometry/vector";
import { NO_WIRE, type Wiring, wireTool } from "./wire";

const start = () => new Handling<Wiring>(wireTool, NO_WIRE);

/** The corners of the wires that were asked for, one entry for each change. */
const wiresOf = ({ sent }: Handling<Wiring>) => sent.map(({ steps }) => steps.map((step) => "wires" in step && step.wires));

describe("a wire", () => {
  it("begins at a click, bends once on its way, and Enter ends it where the pointer is", () => {
    const hand = start().press(10.2, 10.1);
    expect(hand.look(20.2, 30.6).strokes?.map(({ from, to }) => [from, to])).toEqual([
      [[10.16, 10.16], [20.32, 10.16]],
      [[20.32, 10.16], [20.32, 30.48]],
    ]);
    hand.key("Enter", spot(20.2, 30.6));
    expect(hand.sent).toEqual([
      {
        steps: [{ type: "add_wires", page: ITEMS.mainPage, wires: [[[10.16, 10.16], [20.32, 10.16], [20.32, 30.48]]] }],
        label: "Draw wire",
      },
    ]);
    expect(hand.state).toEqual(NO_WIRE);
  });

  it("bends the other way after a slash, also when that is typed with Shift", () => {
    const hand = start().press(10.16, 10.16).key("/").key("Enter", spot(20.32, 30.48));
    expect(wiresOf(hand)).toEqual([[[[[10.16, 10.16], [10.16, 30.48], [20.32, 30.48]]]]]);
    hand.press(10.16, 10.16).key("shift+/").key("Enter", spot(20.32, 30.48));
    expect(wiresOf(hand)[1]).toEqual([[[[10.16, 10.16], [20.32, 10.16], [20.32, 30.48]]]]);
  });

  it("has a corner at each click on an empty place, and none that it does not need", () => {
    const hand = start().press(10.16, 10.16).press(20.32, 10.16).press(30.48, 10.16).press(40.64, 20.32);
    expect(hand.sent).toEqual([]);
    hand.key("Enter", spot(40.64, 30.48));
    expect(wiresOf(hand)).toEqual([[[[[10.16, 10.16], [40.64, 10.16], [40.64, 30.48]]]]]);
  });

  it.each<[string, Vec2, string, Vec2]>([
    ["a pin", [101.4, 105], `pin:${ITEMS.r1}:1`, [101.6, 105.41]],
    ["a wire", [55, 80.3], `wire:${ITEMS.wire}`, [54.61, 80]],
    ["a name", [51, 80.5], `label:${ITEMS.label}`, [50, 80]],
    ["a supply symbol", [100.4, 89], `supply:${ITEMS.supply}`, [100, 90]],
  ])("ends at %s", (_, at, item, end) => {
    const hand = start().press(10.16, 10.16);
    expect(hand.look(...at, item)).toMatchObject({ hovered: item });
    hand.press(...at, item);
    expect(wiresOf(hand)).toEqual([[[[[10.16, 10.16], [end[0], 10.16], end]]]]);
  });

  it("can begin at a pin as well, and goes on from there", () => {
    const hand = start().press(101.4, 105, `pin:${ITEMS.r1}:1`);
    expect(hand.sent).toEqual([]);
    expect(hand.state.corners).toEqual([[101.6, 105.41]]);
  });

  it("ends at its last corner with a click there, or with a double click", () => {
    const hand = start().press(10.16, 10.16).press(20.32, 10.16).press(20.4, 10.1);
    hand.press(10.16, 20.32).press(20.32, 20.32).press(20.32, 20.32, undefined, true);
    expect(wiresOf(hand)).toEqual([
      [[[[10.16, 10.16], [20.32, 10.16]]]],
      [[[[10.16, 20.32], [20.32, 20.32]]]],
    ]);
  });

  it("is nothing without a second place, so that nothing is sent", () => {
    const hand = start().press(10.16, 10.16).press(10.16, 10.16);
    expect([hand.sent, hand.state]).toEqual([[], NO_WIRE]);
    // The second press of a double click that ended one begins no other.
    hand.press(10.16, 10.16, undefined, true);
    expect(hand.state).toEqual(NO_WIRE);
  });

  it("is put away with Escape, and what comes next bends as before", () => {
    const hand = start().press(10.16, 10.16).key("/").press(20.32, 30.48).key("Escape");
    expect(hand.sent).toEqual([]);
    expect(hand.state).toEqual({ corners: [], isUprightFirst: true });
    expect(hand.tool.keys?.Escape).toBeUndefined();
  });

  it("shows where a click goes before it begins, and keeps its corners when the pointer is elsewhere", () => {
    const hand = start();
    expect(hand.look(10.2, 10.1)).toMatchObject({ strokes: [], hovered: undefined });
    // A square of 8 pixels around (10.16, 10.16).
    expect(hand.look(10.2, 10.1).aim?.[0]).toMatchObject({ from: [9.76, 9.76], to: [10.56, 9.76] });
    hand.press(10.16, 10.16).press(20.32, 10.16);
    expect(hand.tool.look(undefined).strokes).toHaveLength(1);
  });
});
