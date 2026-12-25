import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { vi } from "vitest";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { LibraryWindow } from "../../src/features/library";
import type { LeftOut, PartKind, Query } from "../../src/shared/contract";
import { askForPart, type ChosenPart } from "../../src/shared/state/partRequest";
import { FakeFlatRenderer } from "./fakeFlatRenderer";
import { drawAtOnce, lendRenderer, openElectronics } from "./flat";
import { settle } from "./open";

/** Longer than the pause after which the app is asked. */
export const pause = () => act(() => new Promise((resolve) => setTimeout(resolve, 170)));

/** Asks for a part, for which the window of the library opens. */
export async function openLibrary(kind: PartKind = "symbol", text?: string, prepare?: (fake: FakeBackend) => void) {
  drawAtOnce();
  const renderer = lendRenderer(new FakeFlatRenderer());
  const fake = await openElectronics();
  prepare?.(fake);
  const onLeftOut = vi.fn<(leftOut: LeftOut[]) => void>();
  render(<LibraryWindow onLeftOut={onLeftOut} />);
  let chosen: ChosenPart | "nothing" | undefined;
  act(() => void askForPart(kind, text).then((part) => (chosen = part ?? "nothing")));
  await settle();
  await settle();
  return { fake, renderer, onLeftOut, chosen: () => chosen };
}

export const field = () => screen.getByRole<HTMLInputElement>("combobox", { name: "Search" });
export const results = () => screen.queryAllByRole("option");
export const names = () => results().map((result) => result.querySelector("strong")?.textContent);
export const current = () => screen.getByRole("option", { selected: true }).querySelector("strong")?.textContent;
export const type = (text: string) => fireEvent.change(field(), { target: { value: text } });
export const key = async (name: string) => {
  fireEvent.keyDown(field(), { key: name });
  await settle();
};
export const rows = (table: string) =>
  within(screen.getByRole("table", { name: table }))
    .getAllByRole("row")
    .map((row) => [...row.children].map(({ textContent }) => textContent));
export const searches = (fake: { calls: { command: string; args: Record<string, unknown> }[] }) =>
  fake.calls.flatMap(({ command, args }) => (command === "library_search" ? [args.query as Query] : []));
