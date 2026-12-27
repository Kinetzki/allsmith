import type { AtValue, FailedRun, Influence, Measured, Runs, TestSetup, Tolerances, Unit } from "../shared/contract";
import { valuesIn } from "./simulating";

/** What the circuit of the demo does depends on these. */
export interface Values {
  battery: number;
  R1: number;
  C1: number;
  R2: number;
  temperature: number;
}

export const DRAWN: Values = { battery: 5, R1: 10_000, C1: 0.1e-6, R2: 330, temperature: 25 };
const VARYING: { name: keyof Values; kind: keyof Tolerances }[] = [
  { name: "battery", kind: "sources" },
  { name: "C1", kind: "capacitors" },
  { name: "R1", kind: "resistors" },
  { name: "R2", kind: "resistors" },
];
export const MOST_VARYING = VARYING.length;

/** Of a measurement, in one run. */
export type Found = Pick<Measured, "name" | "unit" | "at_least" | "at_most" | "without"> & { value: number | null };
type Measure = (values: Values) => Found[];

interface Played {
  /** Of each run. */
  values: Values[];
  measurements: Measured[];
  runs: Partial<Runs>;
}

/** What so many runs of a test setup find. */
export function playRuns(setup: TestSetup, done: number, measure: Measure): Played | undefined {
  const { variation } = setup;
  if (!variation) return undefined;
  const varied = VARYING.map((part) => {
    const percent = variation.type === "tolerances" ? variation.of[part.kind] : null;
    return { ...part, share: (percent ?? 0) / 100, isKnown: percent !== null };
  });
  const planned = plan(setup, varied, measure).slice(0, done);
  const failures = planned.flatMap((values, index) => failureOf(values, index + 1, setup) ?? []);
  const failed = new Set(failures.map(({ run }) => run));
  const found = planned.map((values, index) => (failed.has(index + 1) ? [] : measure(values)));
  const measured = found.map((all) => all.map(({ value }) => value));
  const isWhole = done === plan(setup, varied, measure).length;
  const hasDrawn = variation.type === "tolerances";
  const measurements = measure(DRAWN).map((one, place) =>
    together(one, measured.map((run) => run[place] ?? null), { hasDrawn, isWhole }),
  );
  const counts = { failed: failures.length, failures: failures.slice(0, 10) };
  if (variation.type !== "tolerances") {
    const values = planned.map((all, index): AtValue => {
      return { run: index + 1, value: all[sweptIn(setup)], measured: measured[index] ?? [] };
    });
    return { values: planned, measurements, runs: { ...counts, ...namesIn(setup), values } };
  }
  const influences =
    variation.way.type === "random" ? [] : measurements.map((_, place) => influencesOn(place, varied, measured));
  const tolerated = varied.filter(({ isKnown }) => isKnown).length;
  const tolerances = { with: tolerated, without: varied.length - tolerated, unreadable: [], influences };
  return { values: planned, measurements, runs: { ...counts, tolerances } };
}

type Varied = (typeof VARYING)[number] & { share: number };

/** The values of all runs, in their order. */
function plan(setup: TestSetup, varied: Varied[], measure: Measure): Values[] {
  const { variation } = setup;
  if (!variation) return [DRAWN];
  if (variation.type !== "tolerances") {
    return valuesIn(variation.values).map((value) => ({ ...DRAWN, [sweptIn(setup)]: value }));
  }
  const towards = (directionOf: (place: number) => number): Values => {
    const valueOf = ({ name, share }: Varied, place: number) => DRAWN[name] * (1 + share * directionOf(place));
    return varied.reduce((values, part, place) => ({ ...values, [part.name]: valueOf(part, place) }), DRAWN);
  };
  if (variation.way.type === "random") {
    const { runs, starting_number } = variation.way;
    const others = Array.from({ length: runs }, (_, run) => towards((place) => noise(starting_number, run, place)));
    return [DRAWN, ...others];
  }
  const single = varied.map((_, own) => towards((place) => Number(place === own)));
  const measured = [DRAWN, ...single].map((values) => measure(values).map(({ value }) => value));
  const extremes = measure(DRAWN).flatMap(({ value }, measurement) => {
    if (value === null) return [];
    const changes = varied.map((_, place) => changeBy(place, measurement, measured));
    return [-1, 1].map((direction) => towards((place) => direction * Math.sign(changes[place] ?? 0)));
  });
  return [DRAWN, ...single, ...extremes];
}

/** From -1 to 1, and always the same for the same numbers. */
function noise(start: number, run: number, place: number): number {
  const wave = Math.sin((start + 1) * (run + 1) * 12.9898 + place * 78.233) * 43_758.5453;
  return 2 * (wave - Math.floor(wave)) - 1;
}

const changeBy = (part: number, measurement: number, measured: (number | null)[][]): number =>
  (measured[1 + part]?.[measurement] ?? 0) - (measured[0]?.[measurement] ?? 0);

const influencesOn = (measurement: number, varied: Varied[], measured: (number | null)[][]): Influence[] =>
  varied
    .map(({ name }, part) => ({ part: name, change: changeBy(part, measurement, measured) }))
    .filter(({ change }) => Math.abs(change) > 1e-9)
    .toSorted((a, b) => Math.abs(b.change) - Math.abs(a.change));

/** What several runs have measured, put together. */
function together(
  { value: _, ...measurement }: Found,
  values: (number | null)[],
  { hasDrawn, isWhole }: { hasDrawn: boolean; isWhole: boolean },
): Measured {
  const { at_least, at_most } = measurement;
  const isJudged = at_least !== undefined || at_most !== undefined;
  const found = values.flatMap((value, index) => (value === null ? [] : [{ value, run: index + 1 }]));
  const good = found.filter(({ value }) => value >= (at_least ?? -Infinity) && value <= (at_most ?? Infinity)).length;
  const hasFailed = good < values.length;
  const verdict = isJudged && (hasFailed || isWhole) ? { passed: !hasFailed } : {};
  const [first] = found;
  if (!first) return { ...measurement, ...verdict, no_value: "net_is_held" };
  const spread = {
    lowest: found.reduce((least, one) => (one.value < least.value ? one : least), first),
    highest: found.reduce((most, one) => (one.value > most.value ? one : most), first),
    ...(hasDrawn && first.run === 1 && { as_drawn: first.value }),
    ...(isJudged && { passed: good }),
    without_value: values.length - found.length,
  };
  return { ...measurement, ...verdict, spread };
}

function sweptIn({ variation }: TestSetup): keyof Values {
  if (variation?.type !== "sweep") return "temperature";
  if ("source" in variation.of) return "battery";
  const { component } = variation.of;
  return component === "R2" || component === "C1" ? component : "R1";
}

const UNITS: Record<keyof Values, Unit> = { battery: "V", R1: "Ω", C1: "F", R2: "Ω", temperature: "°C" };

const namesIn = (setup: TestSetup) => ({ name: sweptIn(setup) as string, unit: UNITS[sweptIn(setup)] });

/** Without a resistor to charge the capacitor, and in great heat, nothing comes out. */
function failureOf(values: Values, run: number, setup: TestSetup): FailedRun | undefined {
  if (values.R1 > 0 && values.temperature <= 100) return undefined;
  const { name, unit } = namesIn(setup);
  const message = "the simulator found no solution at LED, RESET and VCC";
  const error = { code: "NO_SOLUTION" as const, message, details: { places: ["LED", "RESET", "VCC"], time: 0 } };
  return { run, changed: [{ name, value: values[sweptIn(setup)], unit }], error };
}
