import { useMemo, useState } from "react";

import type { Circuit, SavedSetup, SimulationReport, TestSetup } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { type Failure, toFailure } from "../../../shared/ipc/failure";
import { startSimulation, stopSimulation, useSimulation } from "../../../shared/state/simulation";
import { Button, ErrorNote, useAction, useTimeSince } from "../../../shared/ui";
import { reasonFor } from "./corrections";

/** Starts and stops a test setup. Tells how far it has come, whoever started it, and why there is no result. */
export function RunControl({ circuit, saved }: { circuit: Circuit; saved: SavedSetup }) {
  const { report, startedAt = null, isStopping } = useSimulation(saved.id) ?? {};
  const { busy, failure: refusal, run } = useAction();
  const failure = useMemo(() => refusal ?? failureOf(report), [refusal, report]);
  const job = report?.job;
  // What a failure names are places in the test setup of that moment.
  const [told, setTold] = useState({ failure, circuit, setup: saved.setup, job });
  if (told.failure !== failure) setTold({ failure, circuit, setup: saved.setup, job });
  const isOver = refusal !== null && (told.circuit !== circuit || told.job !== job);
  return (
    <>
      {report?.state === "waiting" || report?.state === "running" ? (
        <>
          <Button icon="stop" disabled={isStopping} onClick={() => void run(() => stopSimulation(report.job))}>
            {isStopping ? "Stopping…" : "Stop"}
          </Button>
          <Progress report={report} state={report.state} startedAt={startedAt} />
        </>
      ) : (
        <Button
          icon="run"
          variant="primary"
          disabled={busy}
          onClick={() => void run(() => startSimulation(circuit.id, saved.id))}
        >
          Run
        </Button>
      )}
      {failure && !isOver && (
        <ErrorNote>
          {failure.code === "SETUP_INVALID" ? reasonFor(failure, told.setup) : failure.message}{" "}
          {adviceFor(failure, told.setup)}
        </ErrorNote>
      )}
    </>
  );
}

const PROGRESS = {
  user: { waiting: "Waiting for its turn", running: "Running" },
  agent: { waiting: "Started by an agent, waiting for its turn", running: "Started by an agent, running" },
};

interface ProgressProps {
  report: SimulationReport;
  state: "waiting" | "running";
  startedAt: number | null;
}

/** Nobody knows when it will be done, so nothing here promises an end. */
function Progress({ report: { actor, runs }, state, startedAt }: ProgressProps) {
  const time = useTimeSince(startedAt);
  return (
    <p className="sm-mark">
      {actor === "agent" && <Icon name="agent" size={14} />}
      <span>
        <span role="status">{PROGRESS[actor][state]}</span>
        {runs && state === "running" && `, ${runs.done} of ${runs.of} runs`}
      </span>
      {time}
    </p>
  );
}

function failureOf(report: SimulationReport | undefined): Failure | undefined {
  if (report?.state === "failed") return toFailure(report.error);
  if (report?.state !== "stopped" || report.why === "asked") return undefined;
  return toFailure("it was stopped, because it took longer than 10 minutes");
}

/** What can help where the simulator finds no solution. That depends on how far it had come. */
function adviceFor({ code, message, details }: Failure, { calculation }: TestSetup): string | undefined {
  // Some messages say what to do themselves.
  if (code !== "NO_SOLUTION" || message.includes("from zero")) return undefined;
  const { places, time } = (details ?? {}) as { places?: unknown; time?: unknown };
  if (typeof time === "number" && time > 0) {
    const from = Array.isArray(places) && places.length > 0 ? "there" : "the nets that switch";
    return (
      `A capacitor of 10 pF from ${from} to 0 V can help, ` +
      "because models from files often lack the small capacitances of real parts."
    );
  }
  if (calculation.type !== "over_time") return "Try a calculation over time that begins with everything at 0 V.";
  if (calculation.start !== "at_rest") return undefined;
  return "Try to begin with everything at 0 V, as when it is switched on.";
}
