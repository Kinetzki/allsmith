import type {
  Calculation,
  Circuit,
  Measured,
  Measurement,
  PickedModels,
  Project,
  SavedSetup,
  SimulationModel,
  TestSetup,
} from "../shared/contract";
import { DRAWN, type Found, MOST_VARYING, playRuns, type Values } from "./demoRuns";
import type { FakeSimulator, Played, PlayedCurves } from "./simulating";

const voltage = (net: string): Measurement["of"] => ({ voltage: { plus: { net }, minus: null } });

const measurement = (
  name: string,
  of: Measurement["of"],
  value: Measurement["value"],
  limits: Partial<Measurement> = {},
) => ({
  name,
  of,
  value,
  during: null,
  at_least: null,
  at_most: null,
  ...limits,
});

const setup = (calculation: TestSetup["calculation"], content: Partial<TestSetup> = {}): TestSetup => ({
  zero: null,
  sources: [
    {
      name: "battery",
      plus: { net: "VCC" },
      minus: null,
      gives: { voltage: { type: "constant", value: 5 } },
      inner_resistance: 0.5,
    },
  ],
  loads: [],
  calculation,
  currents: ["R2.1"],
  measurements: [],
  variation: null,
  ...content,
});

const SWITCHING_ON: Calculation = { type: "over_time", duration: 0.008, start: "from_zero", largest_step: null };
const LED_CURRENT = measurement("Current of the LED", { current: "R2.1" }, { type: "highest" }, { at_most: 0.02 });
const RESET_TIME = measurement(
  "Reset is over",
  voltage("RESET"),
  { type: "reached", level: 3 },
  { at_most: 0.001 },
);

const SETUPS: SavedSetup[] = [
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a01",
    name: "Switching on",
    setup: setup(SWITCHING_ON, {
      measurements: [LED_CURRENT, RESET_TIME, measurement("Data line", voltage("MISO"), { type: "average" })],
    }),
    shown: [{ net: "VCC" }, { net: "RESET" }, { net: "LED" }, { current: "R2.1" }],
  },
  { id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a02", name: "At rest", setup: setup({ type: "at_rest" }), shown: [] },
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a03",
    name: "Noise from the battery",
    setup: setup({ type: "over_frequency", from: 10, to: 1e6, points_per_decade: 50, input: "battery" }),
    shown: [{ net: "RESET" }, { net: "LED" }],
  },
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a04",
    name: "Other resistors for the reset",
    setup: setup(SWITCHING_ON, {
      measurements: [RESET_TIME],
      variation: { type: "sweep", of: { component: "R1" }, values: { list: [2200, 4700, 10_000, 22_000, 47_000] } },
    }),
    shown: [{ net: "RESET" }],
  },
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a05",
    name: "In cold and heat",
    setup: setup(SWITCHING_ON, {
      measurements: [LED_CURRENT],
      variation: { type: "temperatures", values: { list: [-40, 25, 85, 125] } },
    }),
    shown: [{ net: "LED" }, { current: "R2.1" }],
  },
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a06",
    name: "As the battery runs down",
    setup: setup(
      { type: "at_rest" },
      {
        measurements: [{ ...LED_CURRENT, value: { type: "at_rest" }, at_least: 0.004 }],
        variation: { type: "sweep", of: { source: "battery" }, values: { range: { from: 1.5, to: 6, count: 10 } } },
      },
    ),
    shown: [{ net: "LED" }, { net: "VCC" }, { current: "R2.1" }],
  },
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a07",
    name: "Worst case",
    setup: setup(SWITCHING_ON, {
      measurements: [LED_CURRENT, RESET_TIME],
      variation: {
        type: "tolerances",
        way: { type: "extremes" },
        of: { resistors: 5, capacitors: 10, inductors: null, sources: 5 },
      },
    }),
    shown: [{ net: "RESET" }],
  },
  {
    id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0a08",
    name: "A hundred boards",
    setup: setup(SWITCHING_ON, {
      measurements: [LED_CURRENT, RESET_TIME],
      variation: {
        type: "tolerances",
        way: { type: "random", runs: 100, starting_number: 0 },
        of: { resistors: 5, capacitors: 20, inductors: null, sources: null },
      },
    }),
    shown: [{ net: "RESET" }],
  },
];

const GREEN_LED: SimulationModel = {
  id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0b01",
  name: "Green LED",
  behavior: {
    origin: "generic",
    file: "Device.lib",
    entry: "LED_GREEN",
    pins: ["A", "K"],
    values: {},
    lines: [".model LED_GREEN D(IS=93.2p RS=42m N=3.73 CJO=2.97p VJ=0.75 M=0.333 TT=4.32u)"],
  },
};
const RED_LED: SimulationModel = {
  id: "5b0f6d1e-2f0e-4f0b-9b43-6d1a7d5e0b02",
  name: "Red LED",
  behavior: { origin: "data_sheet", kind: "led", forward_voltage: 1.8, forward_current: 0.01 },
};

/** With one of everything that a file can have. */
export const MODEL_FILE: PickedModels = {
  path: "D:\\Electronics\\Models\\LEDs.lib",
  models: {
    models: [
      {
        name: "LED_JUNCTION",
        pins: ["1", "2"],
        needs: [],
        presets: {},
        is_used_by_others: true,
        notes: [],
      },
      {
        name: "LED_GREEN_0603",
        pins: ["1", "2", "3"],
        needs: [],
        presets: { VF: "2.1", TJ: "{25+10*VF}" },
        is_used_by_others: false,
        notes: [
          "LED_GREEN_0603, green, 20 mA, with its temperature as a voltage",
          "Revision 2, 14 March 2019",
          "                      cathode",
          "                      | anode",
          "                      | | temperature of the junction",
        ],
      },
      {
        name: "LED_BY_VALUE",
        pins: ["A", "K"],
        needs: ["IS"],
        presets: { N: "1.8", RS: "2.4" },
        is_used_by_others: false,
        notes: [],
      },
    ],
    refused: [
      { model: "LED_BLUE_0603", line: 88, statement: "$CDNENCSTART", reason: "it is encrypted" },
      { model: "LED_RGB", line: 131, statement: "A1 1 0 0 0 0 2 0 0 SCHMITT", reason: "only LTspice has such parts" },
    ],
    left_out: [{ line: 3, statement: ".OPTIONS RELTOL=1e-4 ITL1=400" }],
  },
};

/** Gives the first circuit test setups and its LED a model, to look at simulations in a browser. */
export const withSimulation = (circuits: Circuit[]): Pick<Project, "circuits" | "simulation_models"> => ({
  circuits: circuits.map((circuit, index) => {
    if (index > 0) return circuit;
    const components = circuit.components.map((component) =>
      component.reference === "D1"
        ? { ...component, simulation: { type: "model" as const, model: GREEN_LED.id, copies: [{ A: "2", K: "1" }] } }
        : component,
    );
    return { ...circuit, components, test_setups: SETUPS };
  }),
  simulation_models: [GREEN_LED, RED_LED],
});

/** Lets something come out of them that looks like it could. No two simulations of the same setup are alike. */
export function playSimulations(simulator: FakeSimulator, [circuit]: Circuit[]): void {
  const part = (reference: string) => ({
    component: circuit?.components.find((one) => one.reference === reference)?.id ?? "",
    reference,
  });
  simulator.basis = {
    left_out: [{ ...part("U1"), reason: "no_model", nets: ["BLINK", "MISO", "MOSI", "RESET", "SCK", "VCC"] }],
    models: [{ name: GREEN_LED.name, origin: "generic", components: [part("D1")] }],
    held: ["MISO", "MOSI", "SCK"],
    nothing_to_simulate: 1,
    old_models: [],
  };
  simulator.varying = MOST_VARYING;
  let count = 0;
  simulator.prepare = ({ setup }, done) => {
    const { calculation, variation } = setup;
    if (!variation) count += 1;
    const slowness = variation ? 1 : 1.1 / (1 + 0.25 * (count - 1));
    const measure = (values: Values) => measuredIn(setup, values, slowness);
    const played = playRuns(setup, done, measure);
    simulator.atRest = calculation.type === "at_rest" ? "switched_on_instead" : undefined;
    simulator.curves = curvesFor(calculation.type, played?.values ?? [DRAWN], slowness);
    simulator.measurements = played?.measurements ?? measure(DRAWN).map(alone);
    simulator.runs = played?.runs ?? {};
  };
}

/** What a single run has measured. */
function alone({ value, ...measurement }: Found): Measured {
  const { at_least, at_most } = measurement;
  if (value === null) return { ...measurement, no_value: "net_is_held" };
  if (at_least === undefined && at_most === undefined) return { ...measurement, value };
  return { ...measurement, value, passed: value >= (at_least ?? -Infinity) && value <= (at_most ?? Infinity) };
}

const isOn = (time: number): boolean => time > 0.002 && time % 0.002 < 0.001;
const NOTHING_HOLDS_THEM = { MISO: () => 0, MOSI: () => 0, SCK: () => 0 };

/** The LED while the controller holds BLINK high. */
function lit({ battery, R2, temperature }: Values): { volts: number; amperes: number } {
  const threshold = 1.9 - 0.002 * (temperature - 25);
  const amperes = Math.max((battery - 0.02 - threshold) / (R2 + 13), 0);
  return { volts: Math.min(threshold + 13 * amperes, battery - 0.02), amperes };
}

const delayIn = ({ R1, C1 }: Values, slowness: number): number => R1 * C1 * slowness;

function measuredIn({ calculation, measurements }: TestSetup, values: Values, slowness: number): Found[] {
  if (calculation.type === "over_frequency") return [];
  const reset = -Math.log(1 - 3 / values.battery) * delayIn(values, slowness);
  const all: Found[] = [
    { name: "Current of the LED", unit: "A", value: lit(values).amperes, at_most: 0.02 },
    { name: "Reset is over", unit: "s", value: reset, at_most: 0.001, without: ["U1"] },
    { name: "Data line", unit: "V", value: null },
  ];
  const isAsked = ({ name }: Found) => measurements.some((one) => one.name === name);
  const limited = all.filter(isAsked).map((one): Found => {
    const { at_least, at_most } = measurements.find(({ name }) => name === one.name) ?? {};
    return { ...one, at_least: at_least ?? undefined, at_most: at_most ?? undefined };
  });
  return calculation.type === "over_time" ? limited : limited.slice(0, 1);
}

type InRun = (values: Values) => PlayedCurves;

function curvesFor(type: Calculation["type"], runs: Values[], slowness: number): PlayedCurves {
  if (type === "at_rest") return inEach(runs, atRest);
  return inEach(runs, type === "over_time" ? overTime(slowness) : overFrequency(slowness));
}

/** Curves that know which run they belong to. */
function inEach(runs: Values[], curvesOf: InRun): PlayedCurves {
  const all = runs.map(curvesOf);
  const [first = { nets: {}, currents: {} }] = all;
  const joined = (kind: keyof PlayedCurves) =>
    Object.fromEntries(
      Object.keys(first[kind]).map((name): [string, Played] => {
        return [name, (place, run) => all[run - 1]?.[kind][name]?.(place, run) ?? 0];
      }),
    );
  return { nets: joined("nets"), currents: joined("currents") };
}

const overTime =
  (slowness: number): InRun =>
  (values) => {
    const { battery } = values;
    const { volts, amperes } = lit(values);
    return {
      nets: {
        VCC: (time) => battery * (1 - Math.exp(-time / 0.00004)) - (isOn(time) ? 0.0045 : 0),
        RESET: (time) => battery * (1 - Math.exp(-time / delayIn(values, slowness))),
        BLINK: (time) => (isOn(time) ? battery - 0.02 : 0),
        LED: (time) => (isOn(time) ? volts : 0),
        ...NOTHING_HOLDS_THEM,
      },
      currents: { "R2.1": (time) => (isOn(time) ? amperes : 0) },
    };
  };

const atRest: InRun = (values) => {
  const { battery } = values;
  const { volts, amperes } = lit(values);
  return {
    nets: {
      VCC: () => battery - 0.0045,
      RESET: () => battery - 0.0045,
      BLINK: () => battery - 0.02,
      LED: () => volts,
      ...NOTHING_HOLDS_THEM,
    },
    currents: { "R2.1": () => amperes },
  };
};

/** A low pass, and one of the second order that rises before it falls. */
const overFrequency =
  (slowness: number): InRun =>
  (values) => ({
    nets: {
      RESET: (frequency) => lowPass(frequency * 0.2 * Math.PI * delayIn(values, slowness)),
      LED: (frequency) => {
        const [ratio, damping] = [frequency / 8000, 82.5 / values.R2];
        const [real, imaginary] = [1 - ratio ** 2, 2 * damping * ratio];
        return [-10 * Math.log10(real ** 2 + imaginary ** 2), (-Math.atan2(imaginary, real) * 180) / Math.PI];
      },
    },
    currents: {},
  });

const lowPass = (ratio: number): [gain: number, angle: number] => [
  -10 * Math.log10(1 + ratio ** 2),
  (-Math.atan(ratio) * 180) / Math.PI,
];
