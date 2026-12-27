import { emit } from "@tauri-apps/api/event";

import type {
  Actor,
  Basis,
  Circuit,
  CircuitId,
  Curve,
  JobId,
  Measured,
  Recorded,
  Runs,
  SavedSetup,
  Series,
  SessionError,
  ShownCurves,
  SimulationReport,
  SimulationResults,
  TestSetup,
  TestSetupId,
} from "../shared/contract";
import { newId } from "../shared/model/ids";
import type { FakeSession } from "./fakeSession";
import { find } from "./lists";
import { refusal } from "./refusal";

type Done = Extract<SimulationReport, { state: "done" }>;
type Range = [from: number, to: number];

/** What a net or pin does at each place of the axis in each run. Over frequency those are a gain in dB and an angle. */
export type Played = (place: number, run: number) => number | [gain: number, angle: number];

/** By the names of the nets, and by pins such as `R1.1` for the currents. */
export interface PlayedCurves {
  nets: Record<string, Played>;
  currents: Record<string, Played>;
}

interface Job {
  report: SimulationReport;
  setup: SavedSetup;
  /** What the simulator got to read, which tells whether a result is outdated. */
  text: string;
  curves: PlayedCurves;
}

const MOST_WAITING = 8;

/** Calculates nothing, but tells of its jobs like the app does, and shows the curves that it is given. */
export class FakeSimulator {
  /** What the next simulation to end finds. */
  curves: PlayedCurves = { nets: {}, currents: {} };
  measurements: Measured[] = [];
  /** What it finds in its runs when it has several, besides how many there are. */
  runs: Partial<Runs> = {};
  atRest: Done["at_rest"];
  lessExact: Done["less_exact"];
  /** What the next one to be started rests on, besides the net that counts as 0 V. */
  basis: Omit<Basis, "zero"> = { left_out: [], models: [], held: [], nothing_to_simulate: 0, old_models: [] };
  /** How many values tolerances vary. "Extremes" takes a run for each. */
  varying = 0;
  /** How many milliseconds a simulation takes, or `null` to wait for `finish`. */
  runTime: number | null = null;
  /** Comes right before one ends, to decide what it finds in so many runs. */
  prepare: (setup: SavedSetup, done: number) => void = () => undefined;
  /** All of them in their order, also those that are over. */
  private readonly jobs: Job[] = [];

  constructor(private readonly session: FakeSession) {}

  start(actor: Actor, circuitId: CircuitId, setupId: TestSetupId): SimulationReport {
    const circuit = find(this.session.project.circuits, circuitId);
    const setup = find(circuit.test_setups, setupId);
    const isBusy = this.running !== undefined;
    const of = this.countRuns(setup.setup);
    if (this.jobs.filter(({ report }) => report.state === "waiting").length >= MOST_WAITING) {
      throw refusal("SIMULATOR_BUSY", `${MOST_WAITING} simulations are waiting already`);
    }
    const report: SimulationReport = {
      job: newId(),
      circuit: circuitId,
      test_setup: setupId,
      actor,
      revision: this.session.revision,
      ...(of !== undefined && { runs: { done: 0, of, failed: 0, failures: [] } }),
      rests_on: { zero: setup.setup.zero ?? "GND", ...this.basis },
      state: isBusy ? "waiting" : "running",
    };
    this.jobs.push({ report, setup, text: textOf(circuit, setup), curves: { nets: {}, currents: {} } });
    this.tell(report);
    if (!isBusy) this.goOn(report.job);
    return report;
  }

  stop(id: JobId): null {
    const job = this.jobOf(id);
    const { state, runs } = job.report;
    // What the finished ones of several runs have found is kept.
    const found = runs && runs.done > 0 && this.foundIn(job, runs.done);
    if (state === "waiting" || state === "running") {
      this.end({ ...without(job.report), ...found, state: "stopped", why: "asked" });
    }
    return null;
  }

  /** So many runs of the simulation at work are done. */
  comeTo(done: number): void {
    const { report } = this.jobAtWork();
    if (report.runs) this.tell({ ...report, runs: { ...report.runs, done } });
  }

  /** The simulation at work has come to its end. */
  finish(): void {
    const job = this.jobAtWork();
    this.end({ ...without(job.report), ...this.foundIn(job, job.report.runs?.of ?? 1), state: "done" });
  }

  private foundIn(job: Job, done: number) {
    this.prepare(job.setup, done);
    job.curves = { nets: { ...this.curves.nets }, currents: { ...this.curves.currents } };
    const { measurements, atRest, lessExact } = this;
    const { runs } = job.report;
    return {
      measurements,
      ...(atRest && { at_rest: atRest }),
      ...(lessExact && { less_exact: lessExact }),
      ...(runs && { runs: { ...runs, done, ...this.runs } }),
    };
  }

  fail(error: Pick<SessionError, "code" | "message"> & Partial<SessionError>): void {
    this.end({ ...without(this.jobAtWork().report), state: "failed", error: { details: null, ...error } });
  }

  runOutOfTime(): void {
    this.end({ ...without(this.jobAtWork().report), state: "stopped", why: "took_too_long" });
  }

  results(circuitId: CircuitId, setupId: TestSetupId): SimulationResults {
    const circuit = find(this.session.project.circuits, circuitId);
    const setup = find(circuit.test_setups, setupId);
    const own = this.jobs.filter(({ report }) => report.test_setup === setupId && "measurements" in report);
    const [latest, before] = own.reverse();
    const outdated = latest !== undefined && latest.text !== textOf(circuit, setup);
    return { latest: latest?.report ?? null, before: before?.report ?? null, outdated };
  }

  curvesOf(id: JobId, of: Recorded[], part: Range | null, points: number): ShownCurves {
    const { setup, curves: played, report } = this.jobOf(id);
    const { axis, whole } = axisOf(setup);
    if (axis === null && part) throw refusal("INVALID_ARGS", "a simulation at rest has no parts");
    const all: Recorded[] = [
      ...Object.keys(played.nets).map((net) => ({ net })),
      ...Object.keys(played.currents).map((current) => ({ current })),
    ];
    const curves: Curve[] = [];
    const missing: ShownCurves["missing"] = [];
    for (const one of of.length > 0 ? of : all) {
      const at = "net" in one ? played.nets[one.net] : played.currents[one.current];
      if (!at) {
        missing.push({ ...one, reason: whyMissing(one, report.rests_on) });
        continue;
      }
      const unit = "net" in one ? "V" : "A";
      const [first, last] = part ?? whole;
      const seen: Range = [Math.max(first, whole[0]), Math.min(last, whole[1])];
      for (const run of keptRuns(report)) {
        const isHeld = "net" in one && report.rests_on.held.includes(one.net);
        const curve = { ...(run !== undefined && { run }), ...one, ...(isHeld && { held: true }) };
        const valueAt = (place: number, index: 0 | 1) => [at(place, run ?? 1)].flat()[index] ?? 0;
        const lineOf = (index: 0 | 1) => thinned((place) => valueAt(place, index), axis === "Hz", seen, points);
        if (axis === null) curves.push({ ...curve, unit, value: valueAt(0, 0) });
        else if (axis === "s") curves.push({ ...curve, unit, points: lineOf(0) });
        else curves.push({ ...curve, unit: "dB", points: lineOf(0) }, { ...curve, unit: "°", points: lineOf(1) });
      }
    }
    return { axis, curves, missing };
  }

  /** Where the numbers are when the user keeps the name that the dialog proposes. */
  exportOf(folder: string, id: JobId, of: Recorded[], part: Range | null): string {
    const { missing } = this.curvesOf(id, of, part, 2);
    if (missing.length > 0) throw refusal("NOT_FOUND", missing.map(({ reason }) => reason).join("; "));
    const { report, setup } = this.jobOf(id);
    return `${folder}\\${find(this.session.project.circuits, report.circuit).name}, ${setup.name}.csv`;
  }

  /** The one that was started last. */
  get latest(): SimulationReport | undefined {
    return this.jobs.at(-1)?.report;
  }

  private get running(): Job | undefined {
    return this.jobs.find(({ report }) => report.state === "running");
  }

  private jobAtWork(): Job {
    if (!this.running) throw new Error("No simulation is running.");
    return this.running;
  }

  private jobOf(id: JobId): Job {
    const job = this.jobs.find(({ report }) => report.job === id);
    if (!job) throw refusal("NOT_FOUND", "there is no such simulation");
    return job;
  }

  private countRuns({ variation, measurements }: TestSetup): number | undefined {
    if (!variation) return undefined;
    if (variation.type !== "tolerances") return valuesIn(variation.values).length;
    const { way } = variation;
    return 1 + (way.type === "random" ? way.runs : this.varying + 2 * measurements.length);
  }

  private goOn(id: JobId): void {
    if (this.runTime === null) return;
    const all = this.jobOf(id).report.runs?.of ?? 1;
    const pause = this.runTime / all;
    const goTo = (done: number) => {
      if (this.running?.report.job !== id) return;
      if (done === all) return this.finish();
      this.comeTo(done);
      setTimeout(() => goTo(done + 1), pause);
    };
    setTimeout(() => goTo(1), pause);
  }

  private end(report: SimulationReport): void {
    this.tell(report);
    const next = this.running ? undefined : this.jobs.find(({ report }) => report.state === "waiting");
    if (!next) return;
    this.tell({ ...next.report, state: "running" });
    this.goOn(next.report.job);
  }

  private tell(report: SimulationReport): void {
    this.jobOf(report.job).report = report;
    void emit("simulation", report);
  }
}

/** A report without what only one state has. */
const without = ({ job, circuit, test_setup, actor, revision, runs, rests_on }: SimulationReport) => ({
  job,
  circuit,
  test_setup,
  actor,
  revision,
  ...(runs && { runs }),
  rests_on,
});

/** All values that are tried. */
export function valuesIn(series: Series): number[] {
  if ("list" in series) return series.list;
  const { from, to, count } = series.range;
  return Array.from({ length: count }, (_, index) => from + ((to - from) * index) / (count - 1));
}

/** Of a sweep all runs but the failed ones, and of tolerances the first and the farthest ones (A379). */
function keptRuns(report: SimulationReport): (number | undefined)[] {
  const { runs } = report;
  if (!runs) return [undefined];
  const failed = runs.failures.map(({ run }) => run);
  if (runs.values) return runs.values.map(({ run }) => run).filter((run) => !failed.includes(run));
  const measured = "measurements" in report ? (report.measurements ?? []) : [];
  const farthest = measured.flatMap((one) => ("spread" in one ? [one.spread.lowest.run, one.spread.highest.run] : []));
  return [...new Set([1, ...farthest])].toSorted((a, b) => a - b);
}

/** All that matters to a simulation. Where things stand on the page does not. */
const textOf = ({ components, pages }: Circuit, { setup }: SavedSetup): string =>
  JSON.stringify([
    components.map(({ reference, value, pins, fitted, simulation }) => [reference, value, pins, fitted, simulation]),
    pages.map(({ labels, supplies }) => [...labels, ...supplies].map(({ net }) => net)),
    setup,
  ]);

const whyMissing = (one: Recorded, { zero }: Basis): string => {
  if ("current" in one) {
    return `no current into ${one.current} was recorded; name it in the \`currents\` of a test setup`;
  }
  return one.net === zero
    ? `${zero} is the net that counts as 0 V, so it has no curve`
    : `the simulated circuit has no net ${one.net}`;
};

function axisOf({ setup: { calculation } }: SavedSetup): { axis: "s" | "Hz" | null; whole: Range } {
  switch (calculation.type) {
    case "at_rest":
      return { axis: null, whole: [0, 0] };
    case "over_time":
      return { axis: "s", whole: [0, calculation.duration] };
    case "over_frequency":
      return { axis: "Hz", whole: [calculation.from, calculation.to] };
  }
}

/** So many places are looked at to find the lowest and the highest point of a stretch. */
const LOOKS = 12;

type Point = [place: number, value: number];

/** At most so many points, with the lowest and the highest of every stretch where they are (A312). */
function thinned(at: (place: number) => number, isTenfold: boolean, [from, to]: Range, points: number): Point[] {
  const stretches = Math.max(Math.floor((points - 2) / 2), 1);
  const placeAt = (share: number) => (isTenfold ? from * (to / from) ** share : from + share * (to - from));
  const found: Point[] = [[from, at(from)]];
  for (let stretch = 0; stretch < stretches; stretch += 1) {
    const seen = Array.from({ length: LOOKS }, (_, look): [number, number] => {
      const place = placeAt((stretch + (look + 0.5) / LOOKS) / stretches);
      return [place, at(place)];
    });
    const lowest = seen.reduce((least, point) => (point[1] < least[1] ? point : least));
    const highest = seen.reduce((most, point) => (point[1] > most[1] ? point : most));
    if (lowest === highest) found.push(lowest);
    else found.push(...[lowest, highest].sort(([a], [b]) => a - b));
  }
  found.push([to, at(to)]);
  return found;
}
