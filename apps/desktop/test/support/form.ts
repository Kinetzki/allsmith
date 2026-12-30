import { act, fireEvent, screen } from "@testing-library/react";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import type { Member, PartId, ShapeKind, ShapeRef } from "../../src/shared/contract";
import { backend } from "../../src/shared/ipc/backend";
import { clickShape } from "../../src/shared/state/selection";
import { settle } from "./open";

/** Types into the field with this label, or chooses the option with this text. */
export function fill(label: string, value: string): void {
  const field = screen.getByLabelText(label);
  if (field instanceof HTMLSelectElement) {
    const option = [...field.options].find(({ text }) => text === value);
    if (!option) throw new Error(`${label} offers ${[...field.options].map(({ text }) => text).join(", ")}, not ${value}.`);
    fireEvent.change(field, { target: { value: option.value } });
  } else fireEvent.change(field, { target: { value } });
}

export const tick = (label: string) => fireEvent.click(screen.getByLabelText(label));
export const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));

export async function submit(name: string | RegExp): Promise<void> {
  press(name);
  await settle();
}

/** Both clicks of a double click. By the second one, another button may have taken the place of the first. */
export async function doubleClick(atPlace: () => HTMLElement | undefined): Promise<void> {
  for (const detail of [1, 2]) {
    const button = atPlace();
    if (!button) throw new Error(`There is nothing to be hit by click ${detail}.`);
    fireEvent.click(button, { detail });
    await settle();
    await settle();
  }
}

/** Clicks a tab in the menu bar, which can also tell of problems. */
export const turnTo = (mode: "Parts" | "Assemblies" | "Drawings" | "Circuits" | "Boards") =>
  submit(new RegExp(`^${mode}(,|$)`));

type Args = Record<string, unknown>;

/** Holds back the answers to a command. Each call of the result lets the next one through. */
export function holdBack(fake: FakeBackend, command: string, answer: (args: Args) => unknown): () => Promise<void> {
  const waiting: (() => void)[] = [];
  fake.on(command, (args) => new Promise<void>((resolve) => waiting.push(resolve)).then(() => answer(args)));
  return async () => {
    await settle();
    const next = waiting.shift();
    if (!next) throw new Error(`Nobody waits for an answer to ${command}.`);
    next();
    await settle();
  };
}

/** Holds back the answers to changes, which are then accepted like any other. */
export const holdBackChanges = (fake: FakeBackend) => holdBack(fake, "change_apply", (args) => fake.applyAsUser(args));

/** An open sketch lies in front of the model, so a click on the model has to get past it. */
function clickThroughSketch(): void {
  const canvas = document.querySelector(".sk-canvas:not(.sk-idle)");
  if (!canvas) return;
  let isThrough = false;
  const notice = () => (isThrough = true);
  document.addEventListener("pointerdown", notice);
  fireEvent.pointerDown(canvas, { button: 0 });
  fireEvent.pointerUp(canvas, { button: 0 });
  document.removeEventListener("pointerdown", notice);
  if (!isThrough) throw new Error("The open sketch keeps the click for itself.");
}

/** Clicks a face or edge of a part's first body in the 3D view, as part of an assembly or alone. */
export const pick = (part: PartId, kind: ShapeKind, index: number, instance: string | null = null) =>
  pickOn({ part }, kind, index, instance);

/** The same for whatever an assembly can place. With `extend`, what is selected already stays so. */
export async function pickOn(
  member: Member,
  kind: ShapeKind,
  index: number,
  instance: string | null,
  extend = false,
): Promise<ShapeRef> {
  const { topology } = await backend.query.topology(member);
  const [first] = topology.bodies;
  const info = first?.[kind === "face" ? "faces" : "edges"][index];
  if (!first || !info) throw new Error(`The part has no ${kind} ${index}.`);
  const sceneBody = `${instance ? `${instance}/` : ""}${first.body.feature}:0`;
  clickThroughSketch();
  act(() => clickShape({ sceneBody, instance, member, body: first.body, kind, index, info }, extend));
  return info.reference;
}
