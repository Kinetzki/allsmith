import { FakeBackend } from "./fakeBackend";
import { IDS, sampleProject } from "./sample";

declare global {
  interface Window {
    /** The stand-in backend, to play the agent from the browser's console. */
    demo?: FakeBackend;
  }
}

/** Lets the window run in a plain browser, for looking at the interface. */
export function installDemo(): void {
  const wanted = new URLSearchParams(window.location.search);
  const demo = new FakeBackend(sampleProject(), !wanted.has("start")).install();
  demo.settings = { ...demo.settings, agent_access: wanted.has("agents"), theme: wanted.get("theme") === "dark" ? "dark" : "light" };
  if (wanted.has("broken")) {
    demo.statuses.set(IDS.holeSketch, { type: "failed", code: "REF_LOST", message: "the face it lies on is gone" });
    demo.statuses.set(IDS.hole, { type: "skipped", blocked_by: IDS.holeSketch });
  }
  window.demo = demo;
}
