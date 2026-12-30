import { act, render, screen } from "@testing-library/react";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { id, IDS, rectangle } from "../../src/dev/sample";
import type { FormType } from "../../src/features/panels/forms/definitions";
import { PartTaskPanel } from "../../src/features/panels/TaskPanel";
import type { BodyId, Feature, FeatureKind, ShapeKind, ShapeRef } from "../../src/shared/contract";
import { useSession } from "../../src/shared/state/session";
import { startTask } from "../../src/shared/state/workspace";
import { pick } from "./form";
import { readable } from "./ids";
import { changeAs, openSample, settle } from "./open";

export const POST_SKETCH = id(15);
export const POST = id(16);
/** The step of `openStep`. */
export const STEP = id(17);
export const plate: BodyId = { feature: IDS.plate, index: 0 };
const shape = (kind: ShapeKind) => (name: string): ShapeRef => ({ kind, name: `${IDS.plate}/${name}`, neighbors: [] });
export const edge = shape("edge");
export const face = shape("face");

/** The bracket with a second body, so that every kind of step has something to work on. */
export const steps: Feature[] = [
  {
    id: POST_SKETCH,
    name: "Sketch 3",
    kind: { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities: rectangle(300, 10, 10), constraints: [] } },
  },
  {
    id: POST,
    name: "Post",
    kind: { type: "extrude", sketch: POST_SKETCH, distance: 40, direction: "normal", operation: { type: "new_body" } },
  },
];

export function Panel() {
  const part = useSession((state) => state.snapshot?.project.parts[0]);
  const state = useSession((state) => state.snapshot?.parts[IDS.bracket]);
  return part ? <PartTaskPanel part={part} state={state} /> : null;
}

export async function open(units: "millimeters" | "inches" = "millimeters", ...more: Feature[]) {
  const fake = await openSample((project) => {
    project.units = units;
    project.parts[0]?.features.push(...structuredClone([...steps, ...more]));
  });
  render(<Panel />);
  await settle();
  return fake;
}

/** With two named numbers: a wall of 2 mm and a gap of 0.5 mm. */
export async function openWithNumbers(...more: Feature[]) {
  const fake = await open("millimeters", ...more);
  const set = (name: string, formula: string) => ({ type: "set", name, formula }) as const;
  await changeAs(fake, "agent", [{ type: "edit_numbers", edits: [set("wall", "2"), set("gap", "0.5")] }]);
  fake.applied.length = 0;
  return fake;
}

/** With one more step, whose form is open. */
export async function openStep(kind: FeatureKind) {
  const fake = await open("millimeters", { id: STEP, name: "Under test", kind });
  edit(STEP);
  return fake;
}

export const start = (kind: FormType) => act(() => startTask({ type: "add_feature", kind }));
export const edit = (feature: string) => act(() => startTask({ type: "edit_feature", feature }));
export const input = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
export const choice = (label: string) => screen.getByLabelText<HTMLSelectElement>(label);
export const optionsOf = (label: string) => [...choice(label).options].map(({ text }) => text);
export const chosen = (label: string) => choice(label).selectedOptions[0]?.text;
export const pickPart = (kind: "face" | "edge", index: number) => pick(IDS.bracket, kind, index);
export const alerts = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);

/** What the form asks for, from top to bottom. */
export const asked = () =>
  [...document.querySelectorAll("form .ui-field, form .ui-checkbox")].map((field) =>
    field.classList.contains("ui-checkbox") ? `[${field.textContent}]` : field.firstElementChild?.textContent,
  );

/** The steps that were added or changed, as they were sent. */
export const sent = (fake: FakeBackend) =>
  fake.applied.map(({ commands }) => {
    const [command] = readable(commands);
    if (command?.type === "add_feature") return command.feature;
    if (command?.type === "edit_feature") return command;
    throw new Error(`Sent ${command?.type}.`);
  });
