import { describe, expect, it } from "vitest";

import { circuit, ITEMS } from "../../../../test/support/electronics";
import { savedSetup, SETUP, testSetup } from "../../../../test/support/simulation";
import type { Calculation, Measurand, Measurement, Reading, Signal, Source, Unit } from "../../../shared/contract";
import { Failure } from "../../../shared/ipc/failure";
import { copyOf, newLoad, newMeasurement, newSetup, newSource, withCalculation } from "./beginnings";
import { reasonFor } from "./corrections";
import { limitsInWords, nameFor, readingAs, remeasured, valueUnit } from "./measuring";
import { loadInWords, pointsAsText, pointsFrom, signalAs, sourceInWords } from "./signals";

const plain = (text: string | undefined) => text?.replaceAll("\u00a0", " ");

const VCC = { net: "VCC" };
const U1 = { pin: "U1.3" };
const AT_REST: Calculation = { type: "at_rest" };
const OVER_TIME: Calculation = { type: "over_time", duration: 0.01, start: "at_rest", largest_step: null };
const OVER_FREQUENCY: Calculation = {
  type: "over_frequency",
  from: 2000,
  to: 1e6,
  points_per_decade: 20,
  input: "supply",
};
const VOLTAGE: Measurand = { voltage: { plus: { net: "OUT" }, minus: null } };
const CURRENT: Measurand = { current: "U1.3" };
const POWER: Measurand = { power: "R1" };

const measurement = (content: Partial<Measurement> = {}): Measurement => ({
  name: "Highest voltage at OUT",
  of: VOLTAGE,
  value: { type: "highest" },
  during: null,
  at_least: null,
  at_most: null,
  ...content,
});

describe("the signal of a source", () => {
  const constant: Signal = { type: "constant", value: 3.3 };
  const pulses: Signal = {
    type: "pulses",
    low: 0,
    high: 3.3,
    delay: 0,
    rise: null,
    fall: null,
    width: 0.0005,
    period: 0.001,
  };

  it("T-SIMUI-06: keeps its height when it gets another shape", () => {
    expect(signalAs("sine", constant)).toEqual({ type: "sine", offset: 0, amplitude: 3.3, frequency: 1000 });
    expect(signalAs("pulses", constant)).toEqual(pulses);
    expect(signalAs("points", pulses)).toEqual({ type: "points", points: [[0, 0], [0.001, 3.3]] });
    expect(signalAs("constant", { type: "points", points: [[0, 1], [1, -12], [2, 4]] })).toEqual({
      type: "constant",
      value: -12,
    });
    expect(signalAs("constant", { type: "sine", offset: 1, amplitude: 2, frequency: 50 })).toEqual({
      type: "constant",
      value: 2,
    });
    expect(signalAs("pulses", pulses)).toBe(pulses);
  });

  it.each<[Signal, string]>([
    [constant, "3.3 V at VCC"],
    [pulses, "Pulses up to 3.3 V at VCC"],
    [{ type: "sine", offset: 0, amplitude: 1, frequency: 1000 }, "Sine of 1 kHz at VCC"],
    [{ type: "points", points: [[0, 0]] }, "1 point at VCC"],
    [{ type: "points", points: [[0, 0], [1, 1]] }, "2 points at VCC"],
  ])("T-SIMUI-06: is told in the row of the source: %o", (voltage, words) => {
    const source: Source = { name: "supply", plus: VCC, minus: null, gives: { voltage }, inner_resistance: null };
    expect(plain(sourceInWords(source))).toBe(words);
  });

  it("T-SIMUI-06: names both ends when it does not go to 0 V", () => {
    const ends = { plus: VCC, minus: U1 };
    const source: Source = { name: "bias", ...ends, gives: { current: constant }, inner_resistance: null };
    expect(plain(sourceInWords(source))).toBe("3.3 A between VCC and U1.3");
    const lamp = { name: "lamp", ...ends };
    expect(plain(loadInWords({ ...lamp, draws: { resistance: 470 } }))).toBe("470 Ω between VCC and U1.3");
    expect(plain(loadInWords({ ...lamp, minus: null, draws: { current: 0.02 } }))).toBe("20 mA at VCC");
  });
});

describe("a list of points", () => {
  it("T-SIMUI-06: is written and read with a point in each line", () => {
    const points: [number, number][] = [[0, 0], [0.0015, 5], [0.002, -0.33]];
    expect(pointsAsText(points, "V")).toBe("0 s, 0 V\n1.5 ms, 5 V\n2 ms, -330 mV");
    expect(pointsFrom(pointsAsText(points, "V"), "V")).toEqual(points);
  });

  it.each([
    ["0 0\n0.001 5", [[0, 0], [0.001, 5]]],
    ["0\t0\n1m\t5", [[0, 0], [0.001, 5]]],
    ["0; 0\n\n  1 ms;-5 V  \n", [[0, 0], [0.001, -5]]],
    ["1ms,.5", [[0.001, 0.5]]],
    ["1e-3, 2.5e-1", [[0.001, 0.25]]],
  ])("T-SIMUI-06: is read as a table copies it: %j", (text, points) => {
    expect(pointsFrom(text, "V")).toEqual(points);
  });

  const EXAMPLE = "Enter a time and a value in each line, such as 1 ms, 5.";
  it.each([
    ["", EXAMPLE],
    ["\n \n", EXAMPLE],
    ["0, 0\n5", `Line 2: ${EXAMPLE}`],
    ["0, 0\n\nsoon, 5", "Line 3: Enter a value such as 10 ms or 0.5."],
    ["0, 0\n1 ms, 5 A", "Line 2: Enter a value such as 3.3 V or 100 mV."],
  ])("T-SIMUI-08: says in which line something is wrong: %j", (text, reason) => {
    expect(pointsFrom(text, "V")).toBe(reason);
  });
});

describe("a measurement", () => {
  it.each<[Measurand, Reading, string, Unit]>([
    [VOLTAGE, { type: "at_rest" }, "Voltage at OUT", "V"],
    [CURRENT, { type: "at_rest" }, "Current into U1.3", "A"],
    [POWER, { type: "average" }, "Average power of R1", "W"],
    [VOLTAGE, { type: "lowest" }, "Lowest voltage at OUT", "V"],
    [VOLTAGE, { type: "effective" }, "Effective voltage at OUT", "V"],
    [CURRENT, { type: "ripple" }, "Ripple of the current into U1.3", "A"],
    [VOLTAGE, { type: "at_time", time: 0.005 }, "Voltage at OUT after 5 ms", "V"],
    [VOLTAGE, { type: "reached", level: 3 }, "Time until 3 V at OUT", "s"],
    [CURRENT, { type: "reached", level: 0.02 }, "Time until 20 mA into U1.3", "s"],
    [VOLTAGE, { type: "frequency" }, "Frequency of the voltage at OUT", "Hz"],
    [VOLTAGE, { type: "gain", frequency: 1000 }, "Gain at OUT for 1 kHz", "dB"],
    [VOLTAGE, { type: "angle", frequency: 1000 }, "Angle at OUT for 1 kHz", "°"],
    [VOLTAGE, { type: "highest_gain" }, "Highest gain at OUT", "dB"],
    [VOLTAGE, { type: "cutoff", towards: "higher_frequencies" }, "Cutoff frequency at OUT", "Hz"],
    [
      { voltage: { plus: { net: "OUT" }, minus: U1 } },
      { type: "highest" },
      "Highest voltage between OUT and U1.3",
      "V",
    ],
  ])("T-SIMUI-06: is named after what it measures: %o %o", (of, value, name, unit) => {
    expect([plain(nameFor({ of, value })), valueUnit({ of, value })]).toEqual([name, unit]);
  });

  it("T-SIMUI-06: gets a new name with what it measures, until somebody gives it one", () => {
    const own = measurement();
    expect(remeasured(own, { value: { type: "lowest" } }, []).name).toBe("Lowest voltage at OUT");
    expect(remeasured({ ...own, name: `${own.name} 2` }, { of: CURRENT }, []).name).toBe("Highest current into U1.3");
    expect(remeasured(own, { of: CURRENT }, ["Highest current into U1.3"]).name).toBe("Highest current into U1.3 2");
    expect(remeasured({ ...own, name: "Peak" }, { of: CURRENT }, []).name).toBe("Peak");
    expect(remeasured({ ...own, name: `${own.name} of C1` }, { of: CURRENT }, []).name).toBe(`${own.name} of C1`);
    expect(remeasured(own, { name: "Peak" }, []).name).toBe("Peak");
  });

  it("T-SIMUI-06: keeps its limits only as long as they mean the same", () => {
    const limited = measurement({ at_least: 1, at_most: 3 });
    expect(remeasured(limited, { value: { type: "lowest" } }, [])).toMatchObject({ at_least: 1, at_most: 3 });
    expect(remeasured(limited, { of: CURRENT }, [])).toMatchObject({ at_least: null, at_most: null });
    expect(remeasured(limited, { value: { type: "frequency" } }, [])).toMatchObject({ at_least: null, at_most: null });
  });

  it.each([
    [null, null, undefined],
    [1, null, "At least 1 V"],
    [undefined, 3.3, "At most 3.3 V"],
    [0, 0, "0 V to 0 V"],
  ])("T-SIMUI-07: tells its limits: %s, %s", (least, most, words) => {
    expect(plain(limitsInWords(least, most, "V"))).toBe(words);
  });

  it("T-SIMUI-06: starts with numbers that lie within the calculation", () => {
    expect(readingAs("at_time", OVER_TIME)).toEqual({ type: "at_time", time: 0.01 });
    expect(readingAs("gain", OVER_FREQUENCY)).toEqual({ type: "gain", frequency: 2000 });
    expect(readingAs("angle", { ...OVER_FREQUENCY, from: 1, to: 500 })).toEqual({ type: "angle", frequency: 500 });
    expect(readingAs("gain", { ...OVER_FREQUENCY, from: 1 })).toEqual({ type: "gain", frequency: 1000 });
  });
});

describe("what a test setup begins with", () => {
  it("T-SIMUI-06: a new one is empty and at rest, a copy differs only in its name", () => {
    const step = savedSetup({ shown: [{ net: "OUT" }] });
    const inUse = circuit(ITEMS.circuit, "Blinker", { test_setups: [step, savedSetup({ name: "Test setup 1" })] });
    const made = newSetup(inUse);
    expect(made).toMatchObject({ name: "Test setup 2", shown: [] });
    expect(made.setup).toEqual(testSetup({ sources: [], calculation: AT_REST }));
    const copy = copyOf(step, inUse);
    expect(copy).toEqual({ ...step, id: copy.id, name: "Step 2" });
    expect(new Set([SETUP, made.id, copy.id]).size).toBe(3);
  });

  it("T-SIMUI-06: sources and loads share their names", () => {
    const setup = testSetup({ sources: [newSource(VCC, testSetup())], loads: [newLoad(VCC, testSetup())] });
    expect([...setup.sources, ...setup.loads].map(({ name }) => name)).toEqual(["Source 1", "Load 1"]);
    const [load] = setup.loads;
    expect(newSource(VCC, testSetup({ loads: load && [{ ...load, name: "Source 1" }] })).name).toBe("Source 2");
  });

  it("T-SIMUI-06: a measurement takes the first value of its calculation, under a name that is free", () => {
    const names = [AT_REST, OVER_TIME, OVER_FREQUENCY].map(
      (calculation) => newMeasurement(VOLTAGE, testSetup({ calculation })).name,
    );
    expect(names).toEqual(["Voltage at OUT", "Highest voltage at OUT", "Highest gain at OUT"]);
    expect(newMeasurement(VOLTAGE, testSetup({ measurements: [measurement()] })).name).toBe("Highest voltage at OUT 2");
  });

  it("T-SIMUI-06: another calculation takes the measurements along", () => {
    const setup = testSetup({
      measurements: [
        measurement({ at_most: 5, during: { from: 0, to: 0.005 } }),
        measurement({ name: "Lowest voltage at OUT", value: { type: "lowest" }, at_least: 1 }),
        measurement({ name: "Start", value: { type: "reached", level: 3 }, at_most: 0.001 }),
      ],
    });
    const atRest = withCalculation(setup, "at_rest");
    expect(atRest.calculation).toEqual(AT_REST);
    expect(atRest.measurements).toEqual([
      measurement({ name: "Voltage at OUT", value: { type: "at_rest" }, at_most: 5 }),
      measurement({ name: "Voltage at OUT 2", value: { type: "at_rest" }, at_least: 1 }),
      measurement({ name: "Start", value: { type: "at_rest" } }),
    ]);
    expect(withCalculation(setup, "over_frequency").calculation).toEqual({ ...OVER_FREQUENCY, from: 10 });
    expect(withCalculation(atRest, "over_time").calculation).toEqual(OVER_TIME);
    expect(withCalculation(setup, "over_time")).toEqual(setup);
  });
});

describe("why a test setup is refused", () => {
  const refusal = (field: string, reason: string) =>
    new Failure({ code: "SETUP_INVALID", message: `invalid value for ${field}: ${reason}`, details: { field } });
  const [supply] = testSetup().sources;
  const setup = testSetup({
    sources: supply && [supply, { ...supply, name: "bias" }],
    measurements: [measurement({ name: "Start" })],
  });
  const IN = "edits[0].test_setup.setup.";

  it.each<[string, string, string[], string]>([
    [`${IN}sources[1].name`, "is used twice", ["sources.1.name"], "Is used twice."],
    [`${IN}sources[1].plus`, "must not be empty", ["sources.1.plus.net"], "Must not be empty."],
    [`${IN}sources[1].plus`, "must not be empty", ["sources.1"], "Must not be empty."],
    [`${IN}sources[1].gives.voltage.width`, "is missing", ["sources.1.gives.voltage.period"], "Width: is missing."],
    [`${IN}sources[1].minus`, "must be another place", ["sources.0.plus.net"], "bias: must be another place."],
    [`${IN}measurements[0].value.time`, "must lie within", ["calculation.duration"], "Start: must lie within."],
    [`${IN}calculation.largest_step`, "is too long", ["calculation.duration"], "Largest step: is too long."],
    [`${IN}sources[0].gives.voltage.points[3]`, "is too early", ["sources.0.gives"], "Point 4: is too early."],
    ["edits[0].test_setup.name", "is used twice", ["name"], "Is used twice."],
    ["sources[1].plus", "the circuit has no net VIN", [], "bias: the circuit has no net VIN."],
    ["zero", "is missing", [], "0 V: is missing."],
    ["currents[1]", "there is no pin U1.9", [], "Currents: there is no pin U1.9."],
  ])("T-SIMUI-08: says what is meant, unless it is what was changed: %s", (field, reason, changed, words) => {
    expect(reasonFor(refusal(field, reason), setup, changed)).toBe(words);
  });

  it("T-SIMUI-08: goes without a name where nothing is named", () => {
    const message = "a circuit has at most 100 test setups";
    const failure = new Failure({ code: "LIMIT_REACHED", message, details: null });
    expect(reasonFor(failure, setup)).toBe("A circuit has at most 100 test setups.");
  });
});
