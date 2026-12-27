import type { CircuitEdit, CircuitId, CircuitStep } from "../../shared/contract";
import { type Failure, fieldReason, toFailure } from "../../shared/ipc/failure";
import { itemSelection } from "../../shared/state/itemSelection";
import { apply, changeDraft } from "../../shared/state/session";
import { editor } from "./editor";
import { namesInQuestion, tellOverPage, withOneName } from "./refusals";

/** Resolves to why it was refused, for the field that it comes from. */
type Correction = Promise<string | undefined>;

/** Sends what was typed or ticked in the details. */
export const correct = (circuit: CircuitId, steps: CircuitStep[], label: string): Correction =>
  tried(circuit, steps, (latest) => changeDraft(circuit, latest, label));

/** The same for what no step says, such as another name for a net at one place only. */
export const correctExactly = (circuit: CircuitId, edits: CircuitEdit[], label: string): Correction =>
  tried(circuit, edits, (latest) => apply([{ type: "edit_circuit", circuit, edits: latest }], label));

async function tried<S extends CircuitStep | CircuitEdit>(
  circuit: CircuitId,
  steps: S[],
  send: (steps: S[]) => Promise<unknown>,
): Correction {
  const selected = selectedItems();
  editor.set({ note: undefined });
  try {
    await send(steps);
    return undefined;
  } catch (cause) {
    const failure = toFailure(cause);
    const names = namesInQuestion(circuit, failure);
    if (names) {
      const again = await withOneName(circuit, steps, names);
      return again && tried(circuit, again, send);
    }
    return reasonFor(circuit, failure, selected);
  }
}

/** Runs what is more than edits, such as a question to the app. `asks` takes a failure that the user can help with. */
export async function attempt(
  circuit: CircuitId,
  work: () => Promise<unknown>,
  asks: (failure: Failure) => boolean = () => false,
): Correction {
  const selected = selectedItems();
  editor.set({ note: undefined });
  try {
    await work();
    return undefined;
  } catch (cause) {
    const failure = toFailure(cause);
    return selectedItems() === selected && asks(failure) ? undefined : reasonFor(circuit, failure, selected);
  }
}

function reasonFor(circuit: CircuitId, failure: Failure, selected: string): string | undefined {
  if (selectedItems() === selected) return fieldReason(failure);
  // The field is gone, because something else was selected right after.
  tellOverPage(circuit, failure);
  return undefined;
}

const selectedItems = () => itemSelection.get().selected.join(" ");
