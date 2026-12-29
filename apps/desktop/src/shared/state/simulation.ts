import type { CircuitId, JobId, SimulationReport, TestSetupId } from "../contract";
import { backend } from "../ipc/backend";
import { askAboutLatest, session } from "./session";
import { createStore, useStore } from "./store";

/** A simulation of a saved test setup, whoever started it. */
export interface SimulationJob {
  report: SimulationReport;
  /** When this window heard that it runs. */
  startedAt: number | null;
  /** Whether the user has asked for its end. */
  isStopping: boolean;
}

/** In the order in which they were started. Those that are over give way to the next one of their test setup. */
const simulations = createStore<{ jobs: SimulationJob[] }>({ jobs: [] });

const OVER = 2;

/** Rises from one report of a simulation to the next. A simulation of several runs tells of each that is done. */
function progressOf({ state, runs }: SimulationReport): number {
  if (state === "waiting") return 0;
  if (state !== "running") return OVER;
  return runs ? 1 + runs.done / (runs.of + 1) : 1;
}

export const isOver = (report: SimulationReport): boolean => progressOf(report) === OVER;

/** The app tells of every step of a simulation. What comes late must not take the place of newer news. */
export function hearOfSimulation(report: SimulationReport): void {
  // An agent that sends a test setup along keeps the result for itself (D83).
  if (report.test_setup === null) return;
  const { jobs } = simulations.get();
  const known = jobs.find((job) => job.report.job === report.job);
  if (known && progressOf(report) <= progressOf(known.report)) return;
  const startedAt = known?.startedAt ?? (report.state === "running" ? Date.now() : null);
  const job = { report, startedAt, isStopping: known?.isStopping ?? false };
  const isKept = (other: SimulationJob) => !isOver(other.report) || other.report.test_setup !== report.test_setup;
  const now = known ? jobs.map((other) => (other === known ? job : other)) : [...jobs.filter(isKept), job];
  simulations.set({ jobs: now });
}

/** The simulation of a test setup that is under way, or else what became of the latest. */
export const useSimulation = (setup: TestSetupId | undefined): SimulationJob | undefined =>
  useStore(simulations, ({ jobs }) => {
    const own = jobs.filter(({ report }) => report.test_setup === setup);
    return own.findLast(({ report }) => !isOver(report)) ?? own.at(-1);
  });

/** Comes after the changes that are still on their way, so that they are simulated as well. */
export const startSimulation = (circuit: CircuitId, setup: TestSetupId) =>
  askAboutLatest(async () => hearOfSimulation(await backend.simulation.start(circuit, setup)));

/** Asks for the end of a simulation, whoever started it. The app tells when it is over. */
export async function stopSimulation(job: JobId): Promise<void> {
  mark(job, true);
  try {
    await backend.simulation.stop(job);
  } catch (cause) {
    mark(job, false);
    throw cause;
  }
}

/** For a test setup that is gone. Nobody would see its simulation any more, and the next one would wait for it. */
export async function stopSimulationsOf(setup: TestSetupId): Promise<void> {
  const own = simulations.get().jobs.filter(({ report }) => report.test_setup === setup && !isOver(report));
  await Promise.all(own.map(({ report }) => stopSimulation(report.job)));
}

const mark = (id: JobId, isStopping: boolean) =>
  simulations.set(({ jobs }) => ({ jobs: jobs.map((job) => (job.report.job === id ? { ...job, isStopping } : job)) }));

let seen = session.get().epoch;
session.subscribe(() => {
  const { project, epoch } = session.get();
  if (project && epoch === seen) return;
  seen = epoch;
  if (simulations.get().jobs.length > 0) simulations.set({ jobs: [] });
});
