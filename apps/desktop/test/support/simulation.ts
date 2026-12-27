import { id } from "../../src/dev/sample";
import type { Project, SavedSetup, TestSetup } from "../../src/shared/contract";
import { ITEMS } from "./electronics";

export const SETUP = id(560);
export const OTHER_SETUP = id(561);

/** Ten milliseconds after 5 V come on. */
export const testSetup = (content: Partial<TestSetup> = {}): TestSetup => ({
  zero: null,
  sources: [
    {
      name: "supply",
      plus: { net: "LED" },
      minus: null,
      gives: { voltage: { type: "constant", value: 5 } },
      inner_resistance: null,
    },
  ],
  loads: [],
  calculation: { type: "over_time", duration: 0.01, start: "at_rest", largest_step: null },
  currents: [],
  measurements: [],
  variation: null,
  ...content,
});

export const savedSetup = (content: Partial<SavedSetup> = {}): SavedSetup => ({
  id: SETUP,
  name: "Step",
  setup: testSetup(),
  shown: [],
  ...content,
});

/** Saves these with the circuit of the sample. */
export const withSetups =
  (...setups: SavedSetup[]) =>
  (project: Project): void => {
    const circuit = project.circuits.find((one) => one.id === ITEMS.circuit);
    if (circuit) circuit.test_setups = setups;
  };
