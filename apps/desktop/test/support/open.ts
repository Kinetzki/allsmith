import { act } from "@testing-library/react";

import { FakeBackend } from "../../src/dev/fakeBackend";
import { sampleProject } from "../../src/dev/sample";
import type { Project } from "../../src/shared/contract";
import { backend } from "../../src/shared/ipc/backend";
import { enterProject, handleSessionEvent } from "../../src/shared/state/session";

/** Opens the sample project against a stand-in backend and follows its events like the app does. */
export async function openSample(prepare: (project: Project) => void = () => undefined): Promise<FakeBackend> {
  const project = sampleProject();
  prepare(project);
  const fake = new FakeBackend(project).install();
  await backend.on.session((event) => void handleSessionEvent(event));
  if (fake.info) await enterProject(fake.info);
  return fake;
}

/** Lets pending answers and events reach the screen. */
export const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));
