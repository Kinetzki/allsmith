import { describe, expect, it } from "vitest";

import { ITEMS } from "../../../../test/support/electronics";
import { Handling } from "../../../../test/support/handling";
import { UPRIGHT } from "../../../shared/flat/hold";
import type { Look } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { SymbolPicture } from "./inHand";
import { leaveOpenTool } from "./leaveOpen";
import { type Naming, NO_NAME, netNameTool } from "./netName";
import { NO_SUPPLY, type Supplying, supplyTool } from "./supply";
import { NO_TEXT, textTool, type Writing } from "./text";

const PIN = `pin:${ITEMS.r1}:1`;
const PIN_END: Vec2 = [101.6, 105.41];

/** The words of a look, without how they are drawn. */
const said = ({ words = [] }: Look) => words.map(({ text, at, turn }) => ({ text, at, turn }));

describe("the name of a net", () => {
  const typed = (text: string) => new Handling<Naming>(netNameTool, { typed: text, hold: UPRIGHT });

  it("is needed before anything can be placed", () => {
    for (const text of ["", "  "]) {
      const hand = typed(text).press(10, 10);
      expect([hand.sent, said(hand.look(10, 10))]).toEqual([[], []]);
      expect(hand.tool.hint).toBe("Type the name of the net.");
    }
  });

  it("follows the pointer, and goes to the pin under it or to the grid", () => {
    const hand = typed(" SDA ");
    expect(said(hand.look(10.2, 10.1))).toEqual([{ text: "SDA", at: [10.16, 10.16], turn: 0 }]);
    expect(hand.look(101.4, 105, PIN)).toMatchObject({ hovered: PIN, words: [{ at: PIN_END }] });
    hand.press(101.4, 105, PIN);
    expect(hand.sent).toEqual([
      {
        steps: [{ type: "add_labels", page: ITEMS.mainPage, labels: [{ net: "SDA", at: PIN_END, turn: 0 }] }],
        label: "Add net name",
      },
    ]);
  });

  it("is still there for the next place, but a double click places it only once", () => {
    const hand = typed("SDA").press(10.16, 10.16).press(10.16, 10.16, undefined, true).press(20.32, 10.16);
    expect(hand.sent).toHaveLength(2);
    expect(hand.state.typed).toBe("SDA");
  });

  it("turns with R, and runs the other way with X", () => {
    const hand = typed("SDA").key("r");
    expect(said(hand.look(0, 0))).toEqual([{ text: "SDA", at: [0, 0], turn: 90 }]);
    hand.key("r").key("r").key("r").key("x").press(0, 0);
    expect(hand.sent[0]?.steps).toMatchObject([{ labels: [{ turn: 180 }] }]);
  });

  it("is put away with Escape", () => {
    const hand = typed("SDA").key("r").key("Escape");
    expect(hand.state).toEqual(NO_NAME);
    expect(hand.tool.keys?.Escape).toBeUndefined();
  });
});

describe("a text", () => {
  it("keeps its lines, and stays on the grid also beside a pin", () => {
    const hand = new Handling<Writing>(textTool, { typed: "Keep short\nand wide\n", hold: UPRIGHT });
    hand.key("r").press(101.4, 105, PIN);
    expect(hand.sent).toEqual([
      {
        steps: [
          {
            type: "add_texts",
            page: ITEMS.mainPage,
            texts: [{ text: "Keep short\nand wide", at: [101.6, 105.41], turn: 90, size: null }],
          },
        ],
        label: "Add text",
      },
    ]);
    // Its place is off the grid.
    hand.press(100, 90, `supply:${ITEMS.supply}`);
    expect(hand.sent[1]?.steps).toMatchObject([{ texts: [{ at: [100.33, 90.17] }] }]);
    expect(hand.key("Escape").state).toEqual(NO_TEXT);
    expect(hand.press(10, 10).sent).toHaveLength(2);
  });
});

describe("a supply symbol", () => {
  const kind = { symbol: "power:+5V", net: "+5V" };
  const pictureOf = (hold = UPRIGHT): SymbolPicture => ({ of: { symbol: kind.symbol, unit: 1, hold }, bytes: new Uint8Array([1]) });
  const holding = (picture?: SymbolPicture) =>
    new Handling<Supplying>((state, context) => supplyTool(state, context, picture), { kind, hold: UPRIGHT });

  it("has to be chosen first", () => {
    const hand = new Handling<Supplying>((state, context) => supplyTool(state, context, undefined), NO_SUPPLY);
    expect(hand.press(10, 10).sent).toEqual([]);
    expect(hand.tool.hint).toBe("Choose a supply symbol.");
  });

  it("follows the pointer with its picture, and goes to the pin under it with its net", () => {
    const picture = pictureOf();
    const hand = holding(picture);
    expect(hand.look(101.4, 105, PIN)).toEqual({
      hovered: PIN,
      carried: { what: picture.bytes, by: PIN_END, hold: UPRIGHT, around: [0, 0] },
    });
    hand.press(101.4, 105, PIN);
    expect(hand.sent).toEqual([
      {
        steps: [
          {
            type: "add_supplies",
            page: ITEMS.mainPage,
            supplies: [{ symbol: "power:+5V", net: "+5V", at: PIN_END, turn: 0, mirrored: false }],
          },
        ],
        label: "Add supply symbol",
      },
    ]);
  });

  it("is turned and mirrored in the project's order", () => {
    const hand = holding(pictureOf()).key("r").key("x");
    // Until there is a new picture, the old one is turned as a whole.
    expect(hand.look(0, 0).carried?.hold).toEqual({ degrees: 270, mirrored: true });
    hand.press(0, 0).key("r").press(0, 0);
    expect(hand.sent.map(({ steps }) => steps)).toMatchObject([
      [{ supplies: [{ turn: 90, mirrored: true }] }],
      [{ supplies: [{ turn: 0, mirrored: true }] }],
    ]);
  });

  it("does not turn a picture that was drawn like that already", () => {
    const hold = { degrees: 90, mirrored: false } as const;
    const hand = holding(pictureOf(hold)).key("r");
    expect(hand.look(0, 0).carried?.hold).toEqual(UPRIGHT);
  });

  it("can be placed before there is a picture, and shows where", () => {
    const hand = holding();
    expect(hand.look(10.16, 10.16)).toMatchObject({ aim: [{}, {}, {}, {}] });
    expect(hand.look(10.16, 10.16).carried).toBeUndefined();
    expect(hand.press(10.16, 10.16).sent).toHaveLength(1);
    expect(hand.key("Escape").state).toEqual(NO_SUPPLY);
  });
});

describe("a pin that stays open", () => {
  const tool = () => new Handling<undefined>((_, context) => leaveOpenTool(context), undefined);

  it("is marked by a click, and the cross shows it before", () => {
    const hand = tool();
    const look = hand.look(101.4, 105, PIN);
    expect(look.hovered).toBe(PIN);
    expect(look.strokes?.[0]).toMatchObject({ from: [101.6 - 0.6096, 105.41 - 0.6096], to: [101.6 + 0.6096, 105.41 + 0.6096] });
    hand.press(101.4, 105, PIN).press(101.4, 105, PIN, true);
    expect(hand.sent).toEqual([
      { steps: [{ type: "leave_open", pins: [`${ITEMS.r1}.1`] }], label: "Leave pin open" },
    ]);
  });

  it("loses its mark by another click", () => {
    const hand = tool();
    const marked = `pin:${ITEMS.r1}:2`;
    expect(hand.look(101.6, 98, marked)).toEqual({ hovered: marked, strokes: [] });
    hand.press(101.6, 98, marked);
    expect(hand.sent).toEqual([
      { steps: [{ type: "disconnect", pins: [`${ITEMS.r1}.2`] }], label: "Take mark from pin" },
    ]);
  });

  it("is the only thing that a click means", () => {
    const hand = tool().press(10, 10).press(55, 80, `wire:${ITEMS.wire}`).press(100, 90, `supply:${ITEMS.supply}`);
    expect(hand.sent).toEqual([]);
    expect(hand.look(55, 80, `wire:${ITEMS.wire}`)).toEqual({});
    expect(hand.tool.look(undefined)).toEqual({});
  });
});
