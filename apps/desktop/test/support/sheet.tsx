import { fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";

import { DrawingPane, DrawingPanel, DrawingToolbar, ViewList } from "../../src/features/drawing";
import type { Drawing, Project } from "../../src/shared/contract";
import { useSession } from "../../src/shared/state/session";
import { readable } from "./ids";
import { openSample, settle } from "./open";

type At = [x: number, y: number];

export const exported = vi.fn();

function Sheet() {
  const project = useSession((state) => state.snapshot?.project);
  const [drawing] = project?.drawings ?? [];
  if (!project || !drawing) return null;
  return (
    <>
      <DrawingToolbar project={project} drawing={drawing} onExported={exported} />
      <ViewList drawing={drawing} />
      <DrawingPane drawing={drawing} />
      <DrawingPanel project={project} drawing={drawing} />
    </>
  );
}

/** With this window, the A4 sheet is shown at one pixel per millimetre with a margin of 24. */
export function sizeWindow(): void {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(297 + 48);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(210 + 48);
}

const at = ([x, y]: At) => ({ button: 0, clientX: 24 + x, clientY: 24 + 210 - y });

/** Opens the sample's drawing. Positions are millimetres from the lower left corner of the sheet. */
export async function openSheet(prepare: (drawing: Drawing, project: Project) => void = () => undefined) {
  const fake = await openSample((project) => prepare(project.drawings[0]!, project));
  const { container } = render(<Sheet />);
  await settle();
  await settle();
  const canvas = screen.getByRole("group", { name: "Sheet of Bracket plate" });
  const down = (to: At, target: Element = canvas) => fireEvent.pointerDown(target, at(to));
  const move = (to: At, target: Element = canvas) => fireEvent.pointerMove(target, at(to));
  const up = async (to: At, target: Element = canvas) => {
    fireEvent.pointerUp(target, at(to));
    await settle();
  };
  const clickAt = async (x: number, y: number, target?: Element) => {
    move([x, y], target);
    down([x, y], target);
    await up([x, y], target);
  };
  const drag = async (from: At, to: At, target?: Element) => {
    down(from, target);
    move(to, target);
    await up(to, target);
  };
  const find = (selector: string) => {
    const found = container.querySelector(selector);
    if (!found) throw new Error(`Nothing matches ${selector}.`);
    return found;
  };
  const sent = () => fake.applied.map(({ commands }) => readable(commands));
  return { fake, container, down, move, up, clickAt, drag, find, sent };
}
