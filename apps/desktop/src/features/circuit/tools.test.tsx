import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { countGuides, openPage, openTool, shownWords } from "../../../test/support/circuitPage";
import { sentSteps, shownCircuit } from "../../../test/support/drawing";
import { ITEMS } from "../../../test/support/electronics";
import { picture } from "../../../test/support/flat";
import { fill, press } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";

const PIN_1 = `pin:${ITEMS.r1}:1`;
const PIN_2 = `pin:${ITEMS.r1}:2`;

it.each([
  ["Wire", "w", "Click where the wire begins."],
  ["Net name", "l", "Type the name of the net."],
  ["Supply", "p", "Choose a supply symbol."],
  ["Text", "t", "Type the text."],
  ["Leave open", "q", "Click a pin that stays open on purpose."],
])("T-CIRCUITUI-01: %s opens by its button and by its key, says what to do, and Escape leaves it", async (name, shortcut, hint) => {
  await openPage();
  expect(openTool()).toEqual(["Select"]);
  press(name);
  expect(openTool()).toEqual([name]);
  expect(picture().textContent).toContain(hint);
  await key("Escape");
  expect(openTool()).toEqual(["Select"]);
  await key(shortcut);
  expect(openTool()).toEqual([name]);
  press("Select");
  expect(openTool()).toEqual(["Select"]);
});

describe("T-CIRCUITUI-01: writing a text", () => {
  it("may have several lines, and leaves the tool open for the next one", async () => {
    const { fake, mouse } = await openPage();
    await key("t");
    const field = screen.getByLabelText("Text");
    expect(document.activeElement).toBe(field);
    fill("Text", "Keep short\nand wide");
    // With Shift, Enter begins a new line, which is the field's own business.
    expect(fireEvent.keyDown(field, { key: "Enter", shiftKey: true })).toBe(true);
    expect(fireEvent.keyDown(field, { key: "Enter" })).toBe(false);
    mouse.move([10.16, 10.16]);
    expect(shownWords()).toEqual(["Keep short\nand wide"]);
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toEqual([
      [
        {
          type: "add_texts",
          page: ITEMS.mainPage,
          texts: [{ text: "Keep short\nand wide", at: [10.16, 10.16], turn: 0, size: null }],
        },
      ],
    ]);
    await key("Escape");
    expect([shownWords(), openTool()]).toEqual([[], ["Text"]]);
  });
});

describe("T-CIRCUITUI-01: leaving a pin open", () => {
  it("marks a pin by a click, and takes the mark away by a click on a marked one", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("q");
    mouse.move([101.6, 105.2], PIN_1);
    expect(countGuides(renderer)).toBe(2);
    expect(renderer.last("setHighlight")?.[0]).toBe(PIN_1);
    await mouse.click([101.6, 105.2], PIN_1);
    await mouse.click([101.6, 98], PIN_2);
    await mouse.click([10, 10]);
    expect(sentSteps(fake)).toEqual([
      [{ type: "leave_open", pins: [`${ITEMS.r1}.1`] }],
      [{ type: "disconnect", pins: [`${ITEMS.r1}.2`] }],
    ]);
    expect(shownCircuit().components.find(({ id }) => id === ITEMS.r1)?.pins).toEqual({ "1": { type: "unused" } });
  });
});
