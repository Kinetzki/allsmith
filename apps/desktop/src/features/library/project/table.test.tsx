import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ITEMS, pad } from "../../../../test/support/electronics";
import { click } from "../../../../test/support/flat";
import { fill, holdBackChanges, press } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { correct, field, focused, have, lines, openPart, reasonAt } from "../../../../test/support/projectPart";
import { libraryItem } from "../../../dev/library";
import { id } from "../../../dev/sample";
import type { PadRow, PinRow, Project } from "../../../shared/contract";
import { openDocument } from "../../../shared/state/workspace";

const RESISTOR = { type: "symbol", id: ITEMS.resistorSymbol } as const;
const R_0603 = { type: "footprint", id: ITEMS.resistorFootprint } as const;
const HOLE = { type: "footprint", id: ITEMS.holeFootprint } as const;
const AMPLIFIER = { type: "symbol", id: id(590) } as const;

const withAmplifier = have(libraryItem("symbol", "Amplifier_Operational:LM358"), AMPLIFIER.id);

const FIRST_PIN: PinRow = { number: "1", name: "", kind: "passive" };
const FIRST_PAD: PadRow = { number: "1", at: [-0.8, 0], size: [0.8, 0.95], angle: 0, hole: null };

const pinCommand = (number: string, pin: PinRow) => ({
  commands: [{ type: "edit_symbol", symbol: ITEMS.resistorSymbol, edits: [{ type: "set_pin", number, pin }] }],
  label: "Correct pin",
});
const padCommand = (pad: PadRow, footprint: string = ITEMS.resistorFootprint) => ({
  commands: [{ type: "edit_footprint", footprint, edits: [{ type: "set_pad", index: 0, pad }] }],
  label: "Correct pad",
});

const useInches = (project: Project) => {
  project.units = "inches";
};
const headings = () => screen.getAllByRole("columnheader").map(({ textContent }) => textContent);
const current = () => document.querySelector("tr[aria-current='true']")?.querySelector("input")?.value;

describe("T-LIBRARYUI-02 the table of pins", () => {
  it("T-LIBRARYUI-02 shows number, name and kind of each pin", async () => {
    await openPart({ type: "symbol", id: ITEMS.groundSymbol });
    expect(headings()).toEqual(["Number", "Name", "Kind"]);
    expect(lines("Pins")).toEqual([["1", "GND", "Power input"]]);
  });

  it.each<[string, string, string, PinRow]>([
    ["number", "Number of pin 1", "A3", { ...FIRST_PIN, number: "A3" }],
    ["number with spaces around it", "Number of pin 1", " 7 ", { ...FIRST_PIN, number: "7" }],
    ["name", "Name of pin 1", "IN+", { ...FIRST_PIN, name: "IN+" }],
  ])("T-LIBRARYUI-02 sends the %s when its field is left", async (_, label, text, pin) => {
    const { fake } = await openPart(RESISTOR);
    fill(label, text);
    expect(fake.applied).toEqual([]);
    await correct(label, text);
    expect(fake.applied).toEqual([pinCommand("1", pin)]);
    expect(lines("Pins")[0]).toEqual([pin.number, pin.name, "Passive"]);
    expect(lines("Pins")[1]).toEqual(["2", "", "Passive"]);
  });

  it("T-LIBRARYUI-02 sends it with Enter as well, and takes it back with Escape", async () => {
    const { fake } = await openPart(RESISTOR);
    fill("Number of pin 1", "3");
    fireEvent.keyDown(field("Number of pin 1"), { key: "Escape" });
    expect(lines("Pins")[0]).toEqual(["1", "", "Passive"]);
    fill("Number of pin 1", "3");
    fireEvent.keyDown(field("Number of pin 1"), { key: "Enter" });
    await settle();
    expect(fake.applied).toEqual([pinCommand("1", { ...FIRST_PIN, number: "3" })]);
  });

  it("T-LIBRARYUI-02 sends another kind at once", async () => {
    const { fake } = await openPart(RESISTOR);
    fill("Kind of pin 2", "Open collector");
    await settle();
    expect(fake.applied).toEqual([pinCommand("2", { number: "2", name: "", kind: "open_collector" })]);
  });

  it("T-LIBRARYUI-02 shows a refusal at its field, and leaves the others as they are", async () => {
    const { fake } = await openPart(RESISTOR);
    await correct("Number of pin 1", "2");
    expect(reasonAt("Number of pin 1")).toBe("Two pins would have the number 2.");
    expect(field("Number of pin 1").value).toBe("2");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(reasonAt("Number of pin 2")).toBeUndefined();
    expect(fake.project.symbols[0]?.units[0]?.pins.map(({ number }) => number)).toEqual(["1", "2"]);
    await correct("Name of pin 2", "K");
    expect(lines("Pins")).toEqual([["2", "", "Passive"], ["2", "K", "Passive"]]);
    expect(reasonAt("Number of pin 1")).toBe("Two pins would have the number 2.");
  });

  it("T-LIBRARYUI-02 lets two pins trade their numbers in one step", async () => {
    const { fake } = await openPart(RESISTOR);
    await correct("Number of pin 1", "2");
    press("Swap with pin 2");
    await settle();
    expect(fake.applied.at(-1)).toEqual({
      commands: [
        {
          type: "edit_symbol",
          symbol: ITEMS.resistorSymbol,
          edits: [
            { type: "set_pin", number: "1", pin: { ...FIRST_PIN, number: "2" } },
            { type: "set_pin", number: "2", pin: { ...FIRST_PIN, number: "1" } },
          ],
        },
      ],
      label: "Swap pins",
    });
    // The rows stay where they are, so that one can go on with the next pin.
    expect(lines("Pins")).toEqual([["2", "", "Passive"], ["1", "", "Passive"]]);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("button", { name: /^Swap/ })).toBeNull();
    expect(focused()).toBe("Number of pin 2");
  });

  it("T-LIBRARYUI-02 offers no swap when a number is refused for another reason", async () => {
    await openPart(RESISTOR);
    await correct("Number of pin 1", "");
    expect(reasonAt("Number of pin 1")).toBe("Must not be empty.");
    expect(screen.queryByRole("button", { name: /^Swap/ })).toBeNull();
  });

  it("T-LIBRARYUI-02 says at the field when a swap is refused, too", async () => {
    const { fake } = await openPart(RESISTOR);
    await correct("Number of pin 1", "2");
    fake.refuse("change_apply", { code: "BOARD_BUSY", message: "the router is working on Blinker board" });
    press("Swap with pin 2");
    await settle();
    expect(reasonAt("Number of pin 1")).toBe("The router is working on Blinker board.");
  });

  it("T-LIBRARYUI-02 keeps what was corrected just before in the same row", async () => {
    const { fake } = await openPart(RESISTOR);
    const release = holdBackChanges(fake);
    await correct("Number of pin 1", "3");
    await correct("Name of pin 1", "A");
    expect(fake.applied).toHaveLength(1);
    await release();
    await release();
    expect(fake.applied).toEqual([
      pinCommand("1", { ...FIRST_PIN, number: "3" }),
      pinCommand("3", { number: "3", name: "A", kind: "passive" }),
    ]);
    expect(lines("Pins")[0]).toEqual(["3", "A", "Passive"]);
  });

  it("T-LIBRARYUI-02 follows the changes of others", async () => {
    const { fake } = await openPart(RESISTOR);
    await changeAs(fake, "agent", [
      {
        type: "edit_symbol",
        symbol: ITEMS.resistorSymbol,
        edits: [{ type: "set_pin", number: "2", pin: { number: "2", name: "K", kind: "output" } }],
      },
    ]);
    expect(lines("Pins")).toEqual([["1", "", "Passive"], ["2", "K", "Output"]]);
  });

  it("T-LIBRARYUI-02 hands on a refusal whose field is gone", async () => {
    const { fake, onFailure } = await openPart(RESISTOR);
    const release = holdBackChanges(fake);
    await correct("Number of pin 1", "2");
    act(() => openDocument(R_0603));
    await release();
    expect(onFailure.mock.calls.map(([{ message }]) => message)).toEqual(["Invalid value for edits: two pins would have the number 2."]);
  });
});

describe("T-LIBRARYUI-02 the table of pads", () => {
  it("T-LIBRARYUI-02 shows number, place, size, angle and hole of each pad", async () => {
    await openPart(R_0603);
    expect(headings()).toEqual(["Number", "X (mm)", "Y (mm)", "Width (mm)", "Height (mm)", "Angle (°)", "Hole (mm)"]);
    expect(lines("Pads")).toEqual([
      ["1", "-0.8", "0", "0.8", "0.95", "0", ""],
      ["2", "0.8", "0", "0.8", "0.95", "0", ""],
    ]);
  });

  it("T-LIBRARYUI-02 shows a hole without a number", async () => {
    await openPart(HOLE);
    expect(lines("Pads")).toEqual([["", "0", "0", "0.8", "0.95", "0", "3.2"]]);
    expect(field("Hole of the 1st pad").value).toBe("3.2");
  });

  it.each<[string, string, Partial<PadRow>]>([
    ["Number of pad 1", "A", { number: "A" }],
    ["X of pad 1", "-0.75", { at: [-0.75, 0] }],
    ["Y of pad 1", "10 mil", { at: [-0.8, 0.254] }],
    ["Width of pad 1", "0.05 in", { size: [1.27, 0.95] }],
    ["Height of pad 1", "1", { size: [0.8, 1] }],
    ["Angle of pad 1", "45", { angle: 45 }],
    ["Hole of pad 1", "0.4", { hole: [0.4, 0.4] }],
    ["Hole of pad 1", "0.6 x 0.3", { hole: [0.6, 0.3] }],
    ["Hole of pad 1", "20mil × 10mil", { hole: [0.508, 0.254] }],
  ])("T-LIBRARYUI-02 sends %s when it becomes %s", async (label, text, change) => {
    const { fake } = await openPart(R_0603);
    await correct(label, text);
    expect(fake.applied).toEqual([padCommand({ ...FIRST_PAD, ...change })]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-LIBRARYUI-02 makes a pad on the surface when its hole is taken away", async () => {
    const { fake } = await openPart(HOLE);
    await correct("Hole of the 1st pad", "");
    expect(fake.applied).toEqual([
      padCommand({ number: "", at: [0, 0], size: [0.8, 0.95], angle: 0, hole: null }, ITEMS.holeFootprint),
    ]);
  });

  it("T-LIBRARYUI-02 reads and shows inches in a project that uses them", async () => {
    const { fake } = await openPart(R_0603, useInches);
    expect(headings()).toContain("Width (in)");
    expect(field("X of pad 1").value).toBe("-0.0315");
    await correct("Hole of pad 1", "0.02");
    expect(fake.applied).toEqual([padCommand({ ...FIRST_PAD, hole: [0.508, 0.508] })]);
  });

  it("T-LIBRARYUI-02 shows at the width why it is refused", async () => {
    const { fake } = await openPart(R_0603);
    await correct("Width of pad 1", "0");
    expect(reasonAt("Width of pad 1")).toBe("Must be above 0 and at most 1000 mm.");
    expect(reasonAt("Height of pad 1")).toBeUndefined();
    expect(fake.project.footprints[0]?.pads[0]?.shape).toEqual({ type: "rectangle", size: [0.8, 0.95] });
  });

  it.each([
    ["Hole of pad 1", "wide", "Enter a length such as 12.5 or 1/2 in."],
    ["Hole of pad 1", "1 x 2 x 3", "Enter a diameter, or two lengths for a slot, such as 1 x 0.6."],
    ["Hole of pad 1", "1 x", "Enter a length."],
    ["X of pad 1", "1,5", "Use a dot for decimals."],
  ])("T-LIBRARYUI-02 sends nothing that cannot be read: %s as %s", async (label, text, reason) => {
    const { fake } = await openPart(R_0603);
    await correct(label, text);
    expect(fake.applied).toEqual([]);
    expect(reasonAt(label)).toBe(reason);
  });

  it("T-LIBRARYUI-02 tells pads with the same number apart", async () => {
    const twice = (project: Project) => {
      project.footprints[0]?.pads.push(pad("2", 3, ["F.Cu"]));
    };
    const { fake } = await openPart(R_0603, twice);
    await correct("X of pad 2, the 3rd pad", "4");
    expect(fake.project.footprints[0]?.pads.map(({ at }) => at)).toEqual([[-0.8, 0], [0.8, 0], [4, 0]]);
  });
});

describe("a symbol or footprint and its picture", () => {
  it("marks the row that is worked on, also after its number has changed", async () => {
    const { renderer } = await openPart(RESISTOR);
    expect(renderer.last("setHighlight")).toEqual([undefined, []]);
    act(() => field("Name of pin 1").focus());
    expect(current()).toBe("1");
    expect(renderer.last("setHighlight")).toEqual([undefined, ["pin:1"]]);
    await correct("Number of pin 1", "9");
    expect(renderer.last("setHighlight")).toEqual([undefined, ["pin:9"]]);
  });

  it("leads from a click in the picture to the row", async () => {
    const { renderer } = await openPart(R_0603);
    await click(renderer, "pad:1");
    expect(focused()).toBe("Number of pad 2");
    expect(renderer.last("setHighlight")).toEqual([undefined, ["pad:1"]]);
    act(() => field("X of pad 1").focus());
    await click(renderer, "pad:1");
    expect(focused()).toBe("Number of pad 2");
  });

  it("leads to a row that was not shown yet", async () => {
    const many = ({ footprints: [footprint] }: Project) => {
      if (footprint) footprint.pads = Array.from({ length: 120 }, (_, index) => pad(String(index + 1), index, ["F.Cu"]));
    };
    const { renderer } = await openPart(R_0603, many);
    expect(lines("Pads")).toHaveLength(100);
    expect(screen.getByText("Show all 120 pads")).toBeDefined();
    await click(renderer, "pad:110");
    expect(lines("Pads")).toHaveLength(120);
    expect(focused()).toBe("Number of pad 111");
    // So many rows take two seconds, and more than the usual five on a busy computer.
  }, 20_000);

  it("is renewed after a change without moving what one looks at", async () => {
    const { fake, renderer } = await openPart(RESISTOR);
    const piece = `symbol ${ITEMS.resistorSymbol} 1`;
    const before = String(fake.revision);
    expect(renderer.marks()).toEqual({ [piece]: before });
    renderer.zoom(4, 0, 0);
    await correct("Name of pin 1", "A");
    expect(renderer.marks()).toEqual({ [piece]: String(fake.revision) });
    expect(String(fake.revision)).not.toBe(before);
    expect(renderer.sight.reach).toBe(25);
  });

  it("shows the unit of the pin that is worked on, or the one that is chosen", async () => {
    const { renderer } = await openPart(AMPLIFIER, withAmplifier);
    const shown = () => Object.keys(renderer.marks()).map((name) => name.split(" ").at(-1));
    expect(headings()).toEqual(["Number", "Name", "Kind", "Unit"]);
    expect(within(screen.getByRole("table")).getAllByRole("row")[4]?.lastElementChild?.textContent).toBe("C");
    expect(shown()).toEqual(["1"]);
    act(() => field("Name of pin 5").focus());
    await settle();
    expect(shown()).toEqual(["2"]);
    expect(field("Unit").value).toBe("2");
    fill("Unit", "C");
    await settle();
    expect(shown()).toEqual(["3"]);
  });

  it("says why there is none, and still has the table", async () => {
    const { fake } = await openPart(RESISTOR);
    fake.refuse("library_part_scene", { code: "INTERNAL", message: "this could not be prepared for display" });
    await correct("Name of pin 1", "A");
    expect(screen.getByText("There is no picture. This could not be prepared for display.")).toBeDefined();
    expect(lines("Pins")).toHaveLength(2);
  });
});
