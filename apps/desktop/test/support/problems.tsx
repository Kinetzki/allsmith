import { fireEvent, render, screen, within } from "@testing-library/react";
import { vi } from "vitest";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { CheckedPanel } from "../../src/features/panels";
import type { CheckedItem, Problem } from "../../src/shared/contract";
import { openDocument } from "../../src/shared/state/workspace";
import { electronics } from "./electronics";
import { changeAs, openSample, settle } from "./open";

/** What is left out does not matter to the test. */
export const problem = (content: Partial<Problem> = {}): Problem => ({
  rule: "clearance",
  title: "Copper too close",
  severity: "error",
  items: [],
  text: "two tracks are too close",
  page: null,
  at: [0, 0],
  layer: null,
  sizes: null,
  note: null,
  ...content,
});

export const TOUCHING = problem({
  items: ["track:1", "track:2"],
  layer: "F.Cu",
  text: "the track of LED touches R1",
});
export const NEAR = problem({
  items: ["via:1", "track:2"],
  layer: "B.Cu",
  text: "the via of GND is too close to R2",
});
export const OPEN = problem({
  rule: "unconnected_items",
  title: "Open connection",
  items: ["pad:1", "pad:2"],
  text: "R1 still has to be connected to R2",
});
export const HOLES = problem({
  severity: "warning",
  rule: "hole_to_hole",
  title: "Holes too close",
  items: ["via:1", "via:2"],
  text: "the holes of two vias are too close",
});

export const accepted = (problem: Problem, note = "It works all the same."): Problem => ({ ...problem, note });

/** From now on this is wrong with a circuit or board, as after a change of it. What has a note is accepted. */
export async function spoil(fake: FakeBackend, { type, id }: CheckedItem, problems: Problem[]): Promise<void> {
  fake.problems.set(id, problems);
  const edits = problems.flatMap(({ rule, items, note }) =>
    note === null ? [] : [{ type: "accept_problem", problem: { rule, items, looks: "", note } } as const],
  );
  await changeAs(fake, "user", [
    type === "circuit" ? { type: "edit_circuit", circuit: id, edits } : { type: "edit_board", board: id, edits },
  ]);
}

export const tab = (name: "Details" | "Problems") => screen.getByRole("tab", { name: new RegExp(`^${name}`) });

export async function openTab(name: "Details" | "Problems"): Promise<void> {
  fireEvent.click(tab(name));
  await settle();
}

/** The open list of a circuit or board, without its view. A place is told as the app names it. */
export async function openList(item: CheckedItem, problems: Problem[] = []) {
  const fake = await openSample((project) => Object.assign(project, electronics()));
  const onShow = vi.fn<(problem: Problem) => void>();
  openDocument(item);
  render(
    <CheckedPanel item={item} placeOf={({ page, layer }) => page ?? layer ?? undefined} onShow={onShow}>
      The details
    </CheckedPanel>,
  );
  await spoil(fake, item, problems);
  await openTab("Problems");
  return { fake, onShow };
}

const list = () => screen.getByRole("tabpanel");

/** The open list as one reads it: headings with their numbers, and every problem with its place. */
export const outline = (): string[] =>
  [...list().querySelectorAll("h2, h3, li > button")].map((line) =>
    line.matches("button") ? [...line.children].map(({ textContent }) => textContent).join(" | ") : line.textContent,
  );

/** The row of the problem whose sentence starts like this. */
export const row = (start: string) => within(list()).getByRole("button", { name: new RegExp(`^${start}`) });

export const chosen = (): string[] =>
  [...list().querySelectorAll("[aria-current=true] > :first-child")].map(({ textContent }) => textContent);
