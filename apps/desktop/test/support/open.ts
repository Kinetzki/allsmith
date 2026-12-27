import { act } from "@testing-library/react";

import { FakeBackend } from "../../src/dev/fakeBackend";
import { sampleProject } from "../../src/dev/sample";
import type { Project } from "../../src/shared/contract";
import { backend } from "../../src/shared/ipc/backend";
import { hearOfRouting } from "../../src/shared/state/routing";
import { enterProject, handleSessionEvent } from "../../src/shared/state/session";
import { hearOfSimulation } from "../../src/shared/state/simulation";

/** Opens the sample project against a stand-in backend and follows its events like the app does. */
export async function openSample(prepare: (project: Project) => void = () => undefined): Promise<FakeBackend> {
  const project = sampleProject();
  prepare(project);
  const fake = new FakeBackend(project).install();
  await backend.on.session((event) => void handleSessionEvent(event));
  await backend.on.routing(hearOfRouting);
  await backend.on.simulation(hearOfSimulation);
  if (fake.info) await enterProject(fake.info);
  return fake;
}

/** Lets pending answers and events reach the screen. */
export const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** The copper areas and the check of a board catch up with its last change. */
export async function settleBoard(fake: FakeBackend, board: string): Promise<void> {
  act(() => fake.settle(board));
  await settle();
  await settle();
}

export async function changeAs(fake: FakeBackend, ...change: Parameters<FakeBackend["change"]>): Promise<void> {
  act(() => void fake.change(...change));
  await settle();
  await settle();
}
