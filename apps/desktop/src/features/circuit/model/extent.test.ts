import { describe, expect, it } from "vitest";

import { captionsOf, ITEMS } from "../../../../test/support/electronics";
import { mainPage, spot } from "../../../../test/support/handling";
import type { Label, Project, TextPlace, UnitPlace } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { meantAt } from "./extent";

const [REFERENCE = "", VALUE = ""] = captionsOf(`${ITEMS.r1}:1`);
const LABEL = `label:${ITEMS.label}`;
const NOTE = `text:${ITEMS.note}`;

/** R1 stands at (101.6, 101.6). Its symbol has the reference 2 mm to the right and 1 mm up, 1.27 mm high. */
const withR1 = (place: Partial<UnitPlace>, style: Partial<TextPlace["style"]> = {}) => ({ circuits, symbols }: Project) => {
  Object.assign(circuits[0]?.components.find(({ id }) => id === ITEMS.r1)?.units[0] ?? {}, place);
  Object.assign(symbols.find(({ id }) => id === ITEMS.resistorSymbol)?.reference_text.style ?? {}, style);
};
const withLabel = (content: Partial<Label>) => ({ circuits }: Project) => {
  Object.assign(circuits[0]?.pages[0]?.labels[0] ?? {}, content);
};
const meant = (at: Vec2, item?: string, prepare?: (project: Project) => void) =>
  meantAt(mainPage(prepare), spot(...at, item));

describe("T-CIRCUITUI-04: a click on a page where nothing is drawn", () => {
  it.each<[string, Vec2, string | undefined, ((project: Project) => void)?]>([
    ["between the letters of a reference", [103.6, 102.6], REFERENCE],
    ["between the letters of a value", [103.6, 100.6], VALUE],
    ["past the last letter", [105, 102.6], undefined],
    ["along it when the symbol is turned", [100.6, 104.5], REFERENCE, withR1({ turn: 90 })],
    ["across it when the symbol is turned", [101.5, 103.6], undefined, withR1({ turn: 90 })],
    ["where a mirrored symbol has it", [98.6, 102.6], REFERENCE, withR1({ mirrored: true }, { horizontal: "left" })],
    ["before its first letter there", [100.6, 102.6], undefined, withR1({ mirrored: true }, { horizontal: "left" })],
    ["between the letters of a net name", [52, 81], LABEL],
    ["below a net name", [52, 79.5], undefined],
    ["between the letters of a net name that runs up", [49, 82], LABEL, withLabel({ turn: 90 })],
    ["between the words of a text", [20, 20], NOTE],
  ])("T-CIRCUITUI-04 %s is meant for the text that lies around it", (_, at, expected, prepare) => {
    expect(meant(at, undefined, prepare)).toBe(expected);
  });

  it("T-CIRCUITUI-04 counts the letter of a unit, and leaves out hidden texts", () => {
    const secondLetter: Vec2 = [104.9, 102.6];
    const withUnits = ({ symbols }: Project) => {
      const symbol = symbols.find(({ id }) => id === ITEMS.resistorSymbol);
      if (symbol) symbol.units = [...symbol.units, ...symbol.units];
    };
    expect([meant(secondLetter), meant(secondLetter, undefined, withUnits)]).toEqual([undefined, REFERENCE]);
    const hidden = ({ symbols }: Project) => {
      for (const { reference_text } of symbols) reference_text.hidden = true;
    };
    expect(meant([103.6, 102.6], undefined, hidden)).toBeUndefined();
  });

  it("T-CIRCUITUI-04 leaves everything that is drawn as it is", () => {
    expect(meant([103.6, 102.6], `wire:${ITEMS.wire}`)).toBe(`wire:${ITEMS.wire}`);
  });
});
