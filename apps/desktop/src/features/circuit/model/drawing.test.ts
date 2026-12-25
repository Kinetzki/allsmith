import { describe, expect, it } from "vitest";

import { ITEMS, pin, symbol } from "../../../../test/support/electronics";
import { AT_R1, mainPage, spot } from "../../../../test/support/handling";
import type { CircuitEdit, CircuitStep } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { netNames } from "../../../shared/flat/netNames";
import { endAt } from "./connections";
import { type JoinedNames, joining } from "./joining";
import { isOn, legs, placeOn, straightened } from "./path";
import { supplyKinds } from "./supplies";

const FLAT = { from: [10, 5], to: [30, 5] } as { from: Vec2; to: Vec2 };
const SLANTED = { from: [0, 0], to: [12.7, 6.35] } as { from: Vec2; to: Vec2 };

describe("the way of a wire", () => {
  it.each<[string, Vec2, boolean, Vec2[]]>([
    ["bends once, sideways first", [20, 30], false, [[20, 10], [20, 30]]],
    ["bends once, upwards first", [20, 30], true, [[10, 30], [20, 30]]],
    ["goes straight to the side", [20, 10], true, [[20, 10]]],
    ["goes straight up", [10, 30], false, [[10, 30]]],
  ])("%s", (_, to, isUprightFirst, expected) => {
    expect(legs([10, 10], to, isUprightFirst)).toEqual(expected);
  });

  it.each<[string, Vec2[], Vec2[]]>([
    ["repeated places", [[0, 0], [0, 0], [5, 0], [5, 0]], [[0, 0], [5, 0]]],
    ["places on the way straight ahead", [[0, 0], [5, 0], [9, 0], [9, 4], [9, 6]], [[0, 0], [9, 0], [9, 6]]],
    ["nothing where it goes back", [[0, 0], [5, 0], [2, 0]], [[0, 0], [5, 0], [2, 0]]],
    ["everything when it goes nowhere", [[3, 3], [3, 3]], [[3, 3]]],
  ])("leaves out %s", (_, points, expected) => {
    expect(straightened(points)).toEqual(expected);
  });

  it.each<[string, { from: Vec2; to: Vec2 }, Vec2, boolean]>([
    ["an end", FLAT, [30, 5], true],
    ["a place between the ends", FLAT, [12.345678, 5], true],
    ["a place just behind an end", FLAT, [30.000001, 5], false],
    ["a place a nanometre above", FLAT, [20, 5.000001], false],
    ["a place on a slanted one", SLANTED, [2.54, 1.27], true],
    ["a place beside a slanted one", SLANTED, [2.54, 1.270001], false],
  ])("knows whether %s lies on it", (_, wire, place, expected) => {
    expect(isOn(wire, place)).toBe(expected);
  });

  it.each<[string, { from: Vec2; to: Vec2 }, Vec2, Vec2]>([
    ["on the grid", FLAT, [20.1, 5.4], [20.32, 5]],
    ["at its end when the grid leads past it", FLAT, [30.2, 5], [30, 5]],
    ["on the grid of a slanted one", SLANTED, [2.6, 1.2], [2.54, 1.27]],
    ["at the nearer end of a slanted one otherwise", SLANTED, [11, 5.6], [12.7, 6.35]],
  ])("is met %s", (_, wire, pointer, expected) => {
    expect(placeOn(wire, pointer)).toEqual(expected);
  });
});

describe("where the pointer connects", () => {
  const PIN_1: Vec2 = [101.6, 105.41];

  it.each<[string, Vec2, string | undefined, Vec2, string | undefined]>([
    ["at the pin it points at", [101.9, 104.9], `pin:${ITEMS.r1}:1`, PIN_1, `pin:${ITEMS.r1}:1`],
    ["at the pin that has the point of the grid", [101.3, 105.9], undefined, PIN_1, `pin:${ITEMS.r1}:1`],
    ["on the wire it points at", [55.1, 80.2], `wire:${ITEMS.wire}`, [54.61, 80], `wire:${ITEMS.wire}`],
    ["at the name it points at", [52, 80.9], `label:${ITEMS.label}`, [50, 80], `label:${ITEMS.label}`],
    ["at the supply symbol it points at", [101, 88], `supply:${ITEMS.supply}`, [100, 90], `supply:${ITEMS.supply}`],
    ["with nothing on a symbol beside its pins", AT_R1, `unit:${ITEMS.r1}:1`, AT_R1, undefined],
    ["with nothing beside everything", [10, 10.3], undefined, [10.16, 10.16], undefined],
  ])("%s", (_, at, item, place, met) => {
    expect(endAt(mainPage(), spot(...at, item))).toEqual({ at: place, item: met });
  });

  it("with nothing at a pin that must stay unconnected", () => {
    const open = mainPage(({ symbols }) => {
      const [first] = symbols[0]?.units[0]?.pins ?? [];
      if (first) first.kind = "not_connected";
    });
    expect(endAt(open, spot(101.6, 105.4, `pin:${ITEMS.r1}:1`))).toEqual({ at: PIN_1, item: undefined });
  });
});

describe("the names of the nets", () => {
  it("come from names on pages, supply symbols and pins, each once", () => {
    const { project, circuit } = mainPage();
    expect(netNames(project, circuit)).toEqual(["GND", "LED"]);
  });

  it("come from hidden supply pins as well, but only of symbols that are used", () => {
    const hidden = { ...pin("9", "VDD", 5), kind: "power_input", hidden: true } as const;
    const { project, circuit } = mainPage(({ symbols }) => {
      symbols[0]?.units[0]?.pins.push(hidden, { ...hidden, name: "D10" }, { ...hidden, name: "D2", kind: "input" });
      symbols.push(symbol("unused", "Unused", [{ ...hidden, name: "VEE" }]));
    });
    expect(netNames(project, circuit)).toEqual(["D10", "GND", "LED", "VDD"]);
  });

  it("come from no mark such as PWR_FLAG, which names no net", () => {
    const flag = { ...pin("1", "pwr", 0), kind: "power_output" } as const;
    const { project, circuit } = mainPage(({ symbols, circuits }) => {
      symbols.push(symbol("flag", "PWR_FLAG", [flag]));
      const mark = { id: "s2", symbol: "flag", net: "PWR_FLAG", at: [0, 0], turn: 0, mirrored: false } as const;
      circuits[0]?.pages[0]?.supplies.push({ ...mark, at: [0, 0] });
    });
    expect(netNames(project, circuit)).toEqual(["GND", "LED"]);
  });

  it("come with the usual supplies, and with those that the circuit has already", () => {
    const { project, circuit } = mainPage(({ circuits }) => {
      const supplies = circuits[0]?.pages[0]?.supplies;
      supplies?.push({ id: "s2", symbol: ITEMS.groundSymbol, net: "AGND", at: [0, 0], turn: 0, mirrored: false });
      supplies?.push({ id: "s3", symbol: "gone", net: "VBAT", at: [0, 0], turn: 0, mirrored: false });
    });
    expect(supplyKinds(project, circuit)).toEqual([
      { symbol: "Device:GND", net: "GND" },
      { symbol: "power:+5V", net: "+5V" },
      { symbol: "power:+3V3", net: "+3V3" },
      { symbol: "power:VCC", net: "VCC" },
      { symbol: "Device:GND", net: "AGND" },
    ]);
  });
});

describe("two nets that become one", () => {
  const NAMES: JoinedNames = ["SDA", "SCL"];
  const wire: CircuitStep = { type: "add_wires", page: "p", wires: [[[0, 0], [1, 0]]] };
  const label = (net: string): CircuitStep => ({ type: "add_labels", page: "p", labels: [{ net, at: [0, 0], turn: 0 }] });
  const supply = (net: string | null): CircuitStep => ({
    type: "add_supplies",
    page: "p",
    supplies: [{ symbol: "power:X", net, at: [0, 0], turn: 0, mirrored: false }],
  });
  const connect = (net: string): CircuitStep => ({ type: "connect", net, pins: ["R1.1"] });
  const rename = (from: string, to: string, joins = true): CircuitStep => ({ type: "rename_net", from, to, joins });

  it.each<[string, CircuitStep[], string, string[], CircuitStep[]]>([
    ["a wire between them", [wire], "SDA", ["SCL", "SDA"], [rename("SCL", "SDA"), wire]],
    ["a wire, the other way", [wire], "SCL", ["SCL", "SDA"], [rename("SDA", "SCL"), wire]],
    ["a name that is on the page elsewhere", [label("SDA")], "SCL", ["SCL", "SDA"], [rename("SDA", "SCL"), label("SCL")]],
    ["a name that only comes with the change", [label("SDA")], "SCL", ["SCL"], [label("SCL")]],
    ["a new name that stays", [label("SDA")], "SDA", ["SCL"], [rename("SCL", "SDA"), label("SDA")]],
    ["a supply symbol", [supply("SDA"), supply(null)], "SCL", ["SCL"], [supply("SCL"), supply(null)]],
    ["pins that are connected by name", [connect("SDA")], "SCL", ["SCL"], [connect("SCL")]],
    ["a new name for a net", [rename("SDA", "SCL", false)], "SCL", ["SCL", "SDA"], [rename("SDA", "SCL")]],
    ["the old name for that net", [rename("SDA", "SCL", false)], "SDA", ["SCL", "SDA"], [rename("SCL", "SDA")]],
  ])("keep one name: %s", (_, steps, kept, known, expected) => {
    expect(joining(steps, NAMES, kept, known)).toEqual(expected);
  });

  it("keep one name where it is corrected in place", () => {
    const draw = (first: string, second: string): CircuitEdit => ({
      type: "draw",
      page: "p",
      wires: [],
      labels: [{ id: "l", net: first, at: [0, 0], turn: 0 }],
      supplies: [{ id: "s", symbol: "x", net: second, at: [0, 0], turn: 0, mirrored: false }],
      texts: [],
    });
    expect(joining([draw("SDA", "GND")], NAMES, "SCL", ["GND", "SCL"])).toEqual([draw("SCL", "GND")]);
    expect(joining([draw("GND", "SDA")], NAMES, "SDA", ["GND", "SCL"])).toEqual([
      { type: "rename_net", from: "SCL", to: "SDA", joins: true },
      draw("GND", "SDA"),
    ]);
  });
});
