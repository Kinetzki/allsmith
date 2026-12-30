import { putBoardOverPin } from "./boardOverPin";
import { fillLibrary } from "./demoLibrary";
import { NOT_JUDGED, withProblems } from "./demoProblems";
import { MODEL_FILE, playSimulations, withSimulation } from "./demoSimulation";
import { readSample } from "./drawnSample";
import { COVER_FILE } from "./dxfFiles";
import { FakeBackend } from "./fakeBackend";
import { IDS, sampleProject } from "./sample";

declare global {
  interface Window {
    /** The stand-in backend, to play the agent from the browser's console. */
    demo?: FakeBackend;
  }
}

/** Long enough to see that a board is being worked on. */
const SETTLING_TIME = 900;
/** Long enough to look at the router between two of its rounds. */
const ROUND_TIME = 4000;
/** Long enough to see that the app is looking for places. */
const PLACING_TIME = 2500;
/** Long enough to see that something is simulated. */
const SIMULATION_TIME = 2500;

/** Lets the window run in a plain browser, for looking at the interface. */
export function installDemo(): void {
  const wanted = new URLSearchParams(window.location.search);
  const sample = readSample();
  const { documents, problems } = withProblems(sample.documents);
  const project = putBoardOverPin({ ...sampleProject(), ...documents, ...withSimulation(documents.circuits) });
  const demo = new FakeBackend(project, !wanted.has("start")).install();
  demo.flatScenes = sample.scenes;
  demo.problems = problems;
  demo.notJudged = new Map(project.boards.map(({ id }) => [id, NOT_JUDGED]));
  demo.settlingTime = SETTLING_TIME;
  demo.router.roundTime = ROUND_TIME;
  playSimulations(demo.simulator, project.circuits);
  demo.simulator.runTime = SIMULATION_TIME;
  demo.models.picked = MODEL_FILE;
  fillLibrary(demo.library);
  demo.folder = "D:\\Electronics\\Parts";
  demo.shapes.file = "own-part.step";
  demo.dxf.file = COVER_FILE;
  demo.on("change_arrange", async ({ board, components }) => {
    await new Promise((resolve) => setTimeout(resolve, PLACING_TIME));
    return demo.arrange("user", board as string, components as string[] | null);
  });
  demo.settings = { ...demo.settings, agent_access: wanted.has("agents"), theme: wanted.get("theme") === "dark" ? "dark" : "light" };
  if (wanted.has("broken")) {
    demo.statuses.set(IDS.holeSketch, { type: "failed", code: "REF_LOST", message: "the face it lies on is gone" });
    demo.statuses.set(IDS.hole, { type: "skipped", blocked_by: IDS.holeSketch });
  }
  window.demo = demo;
}
