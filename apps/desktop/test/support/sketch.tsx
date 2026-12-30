import { fireEvent, render, screen } from "@testing-library/react";
import { expect } from "vitest";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { IDS } from "../../src/dev/sample";
import { SketchOverlay, SketchPanel, SketchToolbar } from "../../src/features/sketch";
import type { Command, Project, SketchEdit, SketchGeometry } from "../../src/shared/contract";
import type { PlaneFrame } from "../../src/shared/geometry/camera";
import { startTask } from "../../src/shared/state/workspace";
import { camera, onScreen } from "./fakeRenderer";
import { readable } from "./ids";
import { openSample, settle } from "./open";

export const target = { part: IDS.bracket, feature: IDS.outline };
const plane: PlaneFrame = { origin: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], normal: [0, 0, 1] };

export const emptied = ({ parts: [bracket] }: Project) => {
  const [outline] = bracket!.features;
  bracket!.features = [{ ...outline!, kind: { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities: [], constraints: [] } } }];
};

export async function open(prepare?: (project: Project) => void, feature = target.feature) {
  const fake = await openSample(prepare);
  const shown = { ...target, feature };
  startTask({ type: "sketch", feature });
  const view = render(
    <>
      <SketchToolbar target={shown} />
      <SketchOverlay target={shown} plane={plane} camera={camera} />
      <SketchPanel target={shown} plane={plane} />
    </>,
  );
  return { fake, view, canvas: screen.getByRole("group", { name: /^Sketch Sketch / }) };
}

export async function clickAt(canvas: HTMLElement, x: number, y: number, init = {}) {
  fireEvent.pointerMove(canvas, onScreen(x, y));
  fireEvent.pointerDown(canvas, { button: 0, ...onScreen(x, y), ...init });
  fireEvent.pointerUp(canvas, { button: 0, ...onScreen(x, y), ...init });
  await settle();
}

/** Moves the pointer with the left button down. */
export const dragTo = (canvas: HTMLElement, x: number, y: number) =>
  fireEvent.pointerMove(canvas, { buttons: 1, ...onScreen(x, y) });

export const sent = (fake: FakeBackend): SketchEdit[][] =>
  readable(fake.applied.map(({ commands }) => commands)).map(([command]) => editsOf(command));

export function editsOf(command: Command | undefined): SketchEdit[] {
  if (command?.type !== "edit_sketch") throw new Error(`Sent ${command?.type} instead of a sketch edit.`);
  expect(command).toMatchObject({ part: IDS.bracket, sketch: IDS.outline });
  return command.edits;
}

export const entity = (name: string, geometry: SketchGeometry): SketchEdit => ({
  type: "add_entity",
  entity: { id: name, construction: false, geometry },
});
export const point = (name: string, x: number, y: number) => entity(name, { type: "point", at: [x, y] });
export const line = (name: string, start: string, end: string) => entity(name, { type: "line", start, end });
export const level = (name: string, type: "horizontal" | "vertical", of: string): SketchEdit => ({
  type: "add_constraint",
  constraint: { id: name, rule: { type, line: of } },
});
