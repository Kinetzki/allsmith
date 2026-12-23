import { fireEvent, render, screen, within } from "@testing-library/react";
import { vi } from "vitest";

import { App } from "../../src/app/App";
import { shell } from "../../src/app/shell";
import { FakeBackend } from "../../src/dev/fakeBackend";
import { IDS, sampleProject } from "../../src/dev/sample";
import { createWasmRenderer } from "../../src/features/viewport/renderer/wasm";
import type { Command, Recovery } from "../../src/shared/contract";
import { FakeRenderer } from "./fakeRenderer";
import { settle } from "./open";

export const RENAME: Command = { type: "rename_part", part: IDS.bracket, name: "New name" };

interface Start {
  isOpen?: boolean;
  recovery?: Recovery;
  isDirty?: boolean;
}

/** Shows the whole window on a stand-in backend. */
export async function start({ isOpen = true, recovery = "none", isDirty = false }: Start = {}): Promise<FakeBackend> {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  shell.set({ settings: null, agents: null, question: null, notice: null, failedRecent: null, isSwitching: false });
  const fake = new FakeBackend(sampleProject(), isOpen).install();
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

export const callsOf = (fake: FakeBackend, ...commands: string[]) =>
  fake.calls.filter(({ command }) => commands.includes(command)).map(({ command, args }) => [command, args]);

export const dialog = () => screen.getByRole("dialog");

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
