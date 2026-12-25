import { expect, it } from "vitest";

import { titleOf } from "./libraryNames";
import { unitName } from "./symbolUnits";

it.each([
  [1, "A"],
  [2, "Supply"],
  [3, "C"],
  [26, "Z"],
  [27, "AA"],
  [52, "AZ"],
  [702, "ZZ"],
  [703, "AAA"],
])("calls unit %i of a symbol %s", (unit, expected) => {
  const units = ["", "Supply", ""].map((name) => ({ name, pins: [], drawings: [], texts: [] }));
  expect(unitName({ units }, unit)).toBe(expected);
});

it.each([
  ["Device:R", "R"],
  ["Connector:USB_C:2.0", "USB_C:2.0"],
  ["R", "R"],
])("calls %s of the library %s", (name, expected) => {
  expect(titleOf(name)).toBe(expected);
});
