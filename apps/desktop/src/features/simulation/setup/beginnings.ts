import type {
  Calculation,
  Circuit,
  Load,
  Measurand,
  Measurement,
  Place,
  SavedSetup,
  Source,
  TestSetup,
} from "../../../shared/contract";
import { freeName } from "../../../shared/model/freeName";
import { newId } from "../../../shared/model/ids";
import { distinct, measuredIn, nameFor, usualReading } from "./measuring";

/** Nothing supplies the circuit yet. At rest nothing more has to be known. */
const EMPTY: TestSetup = {
  zero: null,
  sources: [],
  loads: [],
  calculation: { type: "at_rest" },
  currents: [],
  measurements: [],
  variation: null,
};

export const newSetup = ({ test_setups }: Circuit): SavedSetup => ({
  id: newId(),
  name: freeName("Test setup", test_setups),
  setup: EMPTY,
  shown: [],
});

export const copyOf = (saved: SavedSetup, { test_setups }: Circuit): SavedSetup => ({
  ...saved,
  id: newId(),
  name: distinct(saved.name, test_setups.map(({ name }) => name)),
});

/** Sources and loads share their names. */
const suppliers = ({ sources, loads }: TestSetup) => [...sources, ...loads];

export const newSource = (plus: Place, setup: TestSetup): Source => ({
  name: freeName("Source", suppliers(setup)),
  plus,
  minus: null,
  gives: { voltage: { type: "constant", value: 5 } },
  inner_resistance: null,
});

export const newLoad = (plus: Place, setup: TestSetup): Load => ({
  name: freeName("Load", suppliers(setup)),
  plus,
  minus: null,
  draws: { current: 0.01 },
});

export function newMeasurement(of: Measurand, { calculation, measurements }: TestSetup): Measurement {
  const value = usualReading(calculation);
  const name = distinct(nameFor({ of, value }), measurements.map((one) => one.name));
  return { name, of, value, during: null, at_least: null, at_most: null };
}

/** The setup with another calculation. What is measured goes on in the way that this one can give it. */
export function withCalculation(setup: TestSetup, type: Calculation["type"]): TestSetup {
  const calculation = calculationAs(type, setup);
  const measurements = [...setup.measurements];
  for (const [index, one] of setup.measurements.entries()) {
    const others = measurements.flatMap(({ name }, at) => (at === index ? [] : [name]));
    measurements[index] = measuredIn(calculation, one, others);
  }
  return { ...setup, calculation, measurements };
}

/** With numbers that make sense for most circuits. Over frequency one source gives the signal. */
function calculationAs(type: Calculation["type"], { sources, calculation }: TestSetup): Calculation {
  if (type === calculation.type) return calculation;
  switch (type) {
    case "at_rest":
      return { type };
    case "over_time":
      return { type, duration: 0.01, start: "at_rest", largest_step: null };
    case "over_frequency":
      return { type, from: 10, to: 1e6, points_per_decade: 20, input: sources[0]?.name ?? "" };
  }
}
