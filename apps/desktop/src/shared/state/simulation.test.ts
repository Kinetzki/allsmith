import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openSample } from "../../../test/support/open";
import type { SimulationReport } from "../contract";
import { enterProject, session, undo } from "./session";
import { hearOfSimulation, isOver, startSimulation, useSimulation } from "./simulation";

type State = SimulationReport["state"];

const SETUP = "setup";

function report(job: string, state: State, test_setup: string | null = SETUP): SimulationReport {
  const known = {
    job,
    circuit: "circuit",
    test_setup,
    actor: "user" as const,
    revision: 1,
    rests_on: { zero: "GND", left_out: [], models: [], held: [], nothing_to_simulate: 0, old_models: [] },
  };
  switch (state) {
    case "done":
      return { ...known, state, measurements: [] };
    case "stopped":
      return { ...known, state, why: "asked" };
    case "failed":
      return { ...known, state, error: { code: "SIMULATOR_FAILED", message: "it gave up", details: null } };
    default:
      return { ...known, state };
  }
}

/** One that has several runs. */
const atRun = (job: string, done: number, of = 5): SimulationReport => ({
  ...report(job, "running"),
  runs: { done, of, failed: 0, failures: [] },
});

/** What a panel for the test setup shows after each of these. */
async function hearing(...reports: SimulationReport[]): Promise<string[]> {
  await openSample();
  const { result } = renderHook(() => useSimulation(SETUP)?.report);
  return reports.map((one) => {
    act(() => hearOfSimulation(one));
    return result.current ? `${result.current.job} ${result.current.state}` : "nothing";
  });
}

describe("news of simulations", () => {
  it("T-SIMUI-01: does not go back when something comes late", async () => {
    const late = [report("a", "running"), report("a", "waiting")];
    const heard = await hearing(report("a", "waiting"), report("a", "done"), ...late);
    expect(heard).toEqual(["a waiting", "a done", "a done", "a done"]);
  });

  it("T-SIMUI-01: is about the one that is under way, before those that are over", async () => {
    const heard = await hearing(
      report("a", "running"),
      report("b", "waiting"),
      report("b", "stopped"),
      report("a", "failed"),
      report("c", "running"),
      report("c", "stopped"),
    );
    expect(heard).toEqual(["a running", "b waiting", "a running", "b stopped", "c running", "c stopped"]);
  });

  it("T-SIMUI-10: tells of every run that is done, and does not go back", async () => {
    await openSample();
    const { result } = renderHook(() => useSimulation(SETUP));
    const heard = [
      atRun("a", 0),
      atRun("a", 2),
      atRun("a", 1),
      // "Extremes" can need fewer runs than it says at first.
      atRun("a", 3, 4),
      atRun("a", 4, 4),
      report("a", "running"),
      report("a", "done"),
      atRun("a", 4, 4),
    ].map((one) => {
      act(() => hearOfSimulation(one));
      const { state, runs } = result.current?.report ?? {};
      return `${state} ${runs?.done}`;
    });
    expect(heard).toEqual([
      "running 0",
      "running 2",
      "running 2",
      "running 3",
      "running 4",
      "running 4",
      "done undefined",
      "done undefined",
    ]);
  });

  it("is not about other test setups, nor about those that agents send along", async () => {
    const heard = await hearing(report("a", "running", "other"), report("b", "running", null), report("c", "waiting"));
    expect(heard).toEqual(["nothing", "nothing", "c waiting"]);
  });

  it("is forgotten when the project is opened anew", async () => {
    await hearing(report("a", "failed"));
    const { result } = renderHook(() => useSimulation(SETUP));
    expect(result.current && isOver(result.current.report)).toBe(true);
    const { project } = session.get();
    await act(() => enterProject(project!));
    expect(result.current).toBeUndefined();
  });

  it("starts nothing before the changes that are still on their way", async () => {
    const fake = await openSample();
    const order: string[] = [];
    fake.on("simulation_start", () => {
      order.push("start");
      return report("a", "running");
    });
    fake.on("change_undo", async () => {
      await new Promise((resolve) => setTimeout(resolve, 5));
      order.push("undo");
      return { revision: 2, changed: [], failures: [], skipped: [], warnings: [] };
    });
    await Promise.all([undo(), startSimulation("circuit", SETUP)]);
    expect(order).toEqual(["undo", "start"]);
  });
});
