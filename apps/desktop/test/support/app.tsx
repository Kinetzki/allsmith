import { fireEvent, render, screen, within } from "@testing-library/react";
import { vi } from "vitest";

import { App } from "../../src/app/App";
import { shell } from "../../src/app/shell";
import { FakeBackend } from "../../src/dev/fakeBackend";
import { IDS, sampleProject } from "../../src/dev/sample";
import type { Command, Project, Recovery } from "../../src/shared/contract";
import { createWasmRenderer } from "../../src/shared/renderer/wasm";
import { electronics } from "./electronics";
import { FakeRenderer } from "./fakeRenderer";
import { drawLibrary, drawScenes, lendRenderer } from "./flat";
import { settle } from "./open";

export const RENAME: Command = { type: "rename_part", part: IDS.bracket, name: "New name" };

/** Prepares a project with nothing but a circuit and its board. */
export const onlyElectronics = (content: Partial<Project> = {}) => (project: Project) => {
  Object.assign(project, { parts: [], assemblies: [], drawings: [] }, electronics(), content);
};

interface Start {
  isOpen?: boolean;
  recovery?: Recovery;
  isDirty?: boolean;
  prepare?(project: Project): void;
}

/** Shows the whole window on a stand-in backend. */
export async function start({ isOpen = true, recovery = "none", isDirty = false, prepare }: Start = {}): Promise<FakeBackend> {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  shell.set({ settings: null, agents: null, question: null, notice: null, failedRecent: null, isSwitching: false });
  const project = sampleProject();
  prepare?.(project);
  const fake = new FakeBackend(project, isOpen).install();
  drawScenes(fake);
  drawLibrary(fake);
  if (fake.info) fake.info.recovery = recovery;
  if (isDirty) fake.change("user", [RENAME]);
  render(<App />);
  await settle();
  await settle();
  return fake;
}

/** Like `start`, with a 3D view that writes down what it is told. */
export async function startWithView(): Promise<{ fake: FakeBackend; renderer: FakeRenderer }> {
  const renderer = new FakeRenderer();
  vi.mocked(createWasmRenderer).mockResolvedValueOnce(renderer);
  return { fake: await start(), renderer };
}

/** Like `start`, with a view for pages and boards that writes down what it is told. */
export async function startWithFlatView(prepare: (project: Project) => void) {
  const renderer = lendRenderer();
  return { fake: await start({ prepare }), renderer };
}

export const callsOf = (fake: FakeBackend, ...commands: string[]) =>
  fake.calls.filter(({ command }) => commands.includes(command)).map(({ command, args }) => [command, args]);

/** The one on top. What lies below cannot be reached. */
export const dialog = () => screen.getAllByRole("dialog").at(-1)!;

export async function answer(name: string): Promise<void> {
  fireEvent.click(within(dialog()).getByRole("button", { name }));
  await settle();
}

/** Picks an entry of the File menu. */
export async function choose(entry: string): Promise<void> {
  fireEvent.click(screen.getByRole("button", { name: "File" }));
  fireEvent.click(screen.getByText(entry));
  await settle();
}

export async function shortcut(key: string, target: Element | Window = window): Promise<void> {
  fireEvent.keyDown(target, { key, ctrlKey: true });
  await settle();
}

export const text = (role: "alert" | "status") =>
  screen
    .queryAllByRole(role)
    .map(({ textContent }) => textContent)
    .join("\n");
