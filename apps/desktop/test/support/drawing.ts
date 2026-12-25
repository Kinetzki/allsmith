import { act } from "@testing-library/react";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import type { Actor, Circuit, CircuitEdit, CircuitStep, Command, Project } from "../../src/shared/contract";
import { session } from "../../src/shared/state/session";
import { ITEMS } from "./electronics";
import { settle } from "./open";

/** The steps that the app was asked for, one entry for each change. */
export const sentSteps = (fake: FakeBackend): CircuitStep[][] =>
  fake.calls.flatMap(({ command, args }) => (command === "change_draft" ? [args.steps as CircuitStep[]] : []));

/** What the undo steps of these changes are called. */
export const sentLabels = (fake: FakeBackend): unknown[] =>
  fake.calls.flatMap(({ command, args }) => (command === "change_draft" ? [args.label] : []));

/** The exact edits of a circuit that the app was asked for, one entry for each change. */
export const sentEdits = (fake: FakeBackend): CircuitEdit[][] =>
  fake.applied.flatMap(({ commands }) =>
    commands.flatMap((command: Command) => (command.type === "edit_circuit" ? [command.edits] : [])),
  );

export async function draftAs(fake: FakeBackend, actor: Actor, steps: CircuitStep[]): Promise<void> {
  act(() => void fake.draft(actor, ITEMS.circuit, steps, "Draw"));
  await settle();
  await settle();
}

/** The circuit of the sample as the window has it. */
export function shownCircuit(): Circuit {
  const circuit = session.get().snapshot?.project.circuits[0];
  if (!circuit) throw new Error("The window has no circuit.");
  return circuit;
}

/** Puts components of the sample somewhere else on their page. */
export const standingAt =
  (places: Record<string, [number, number]>) =>
  ({ circuits }: Project): void => {
    for (const { id, units } of circuits[0]?.components ?? []) {
      const at = places[id];
      if (at && units[0]) units[0].at = at;
    }
  };
