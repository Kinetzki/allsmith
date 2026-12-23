import { act, render, screen } from "@testing-library/react";

import { id, IDS, rectangle } from "../../src/dev/sample";
import type { FormType } from "../../src/features/panels/forms/definitions";
import { PartTaskPanel } from "../../src/features/panels/TaskPanel";
import type { BodyId, Feature, ShapeRef } from "../../src/shared/contract";
import { useSession } from "../../src/shared/state/session";
import { startTask } from "../../src/shared/state/workspace";
import { pick } from "./form";
import { openSample, settle } from "./open";

export const POST_SKETCH = id(15);
export const POST = id(16);
export const plate: BodyId = { feature: IDS.plate, index: 0 };
export const edge = (name: string): ShapeRef => ({ kind: "edge", name: `${IDS.plate}/${name}`, neighbors: [] });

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

export const start = (kind: FormType) => act(() => startTask({ type: "add_feature", kind }));
export const edit = (feature: string) => act(() => startTask({ type: "edit_feature", feature }));
export const input = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
export const choice = (label: string) => screen.getByLabelText<HTMLSelectElement>(label);
export const optionsOf = (label: string) => [...choice(label).options].map(({ text }) => text);
export const chosen = (label: string) => choice(label).selectedOptions[0]?.text;
export const pickPart = (kind: "face" | "edge", index: number) => pick(IDS.bracket, kind, index);
