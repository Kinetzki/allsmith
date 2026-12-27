import type { CircuitId, SimulationReport, TestSetupId } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useSession } from "../../../shared/state/session";
import { isOver, useSimulation } from "../../../shared/state/simulation";
import { type Reply, useReplyInTurn } from "../../../shared/state/useReply";

type In<State extends SimulationReport["state"]> = Extract<SimulationReport, { state: State }>;

/** A simulation with a result. One that was stopped has that of the runs that were done by then (A378). */
export type Finished = In<"done"> | In<"stopped">;

interface Results {
  /** Nothing as long as the test setup has not been simulated. */
  latest: Finished | undefined;
  before: Finished | undefined;
  /** Whether something that matters to the latest was changed since (A302). */
  isOutdated: boolean;
}

/** Whether the latest is known to be what the simulator would find now. Right after a change nobody knows. */
export function useIsCurrent(results: Reply<Results, Question> | undefined): boolean {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  return results?.value?.isOutdated === false && results.question.since[0] === revision;
}

interface Question {
  circuit: CircuitId;
  setup: TestSetupId;
  /** Asked again after every change, and when a simulation is over. */
  since: [revision: number | undefined, over: string | undefined];
}

/** What the last simulations of a test setup brought. */
export function useResults(circuit: CircuitId, setup: TestSetupId | undefined): Reply<Results, Question> | undefined {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const report = useSimulation(setup)?.report;
  const over = report && isOver(report) ? report.job : undefined;
  const question: Question | undefined = setup === undefined ? undefined : { circuit, setup, since: [revision, over] };
  const reply = useReplyInTurn(question, async ({ circuit, setup }): Promise<Results> => {
    const { latest, before, outdated } = await backend.simulation.results(circuit, setup);
    return { latest: finished(latest), before: finished(before), isOutdated: outdated };
  });
  return reply?.question.setup === setup ? reply : undefined;
}

const finished = (report: SimulationReport | null): Finished | undefined =>
  report?.state === "done" || report?.state === "stopped" ? report : undefined;
