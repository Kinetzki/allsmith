import type { ChangeOutcome, CircuitId, CircuitStep } from "../../shared/contract";
import type { Answer } from "../../shared/flat/tool";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { changeDraft } from "../../shared/state/session";
import { editor } from "./editor";
import { namesInQuestion, tellOverPage, withOneName } from "./refusals";

/** Sends what a tool did. A refusal is shown over the page until something else is tried. */
export function change(circuit: CircuitId, steps: CircuitStep[], label: string): Answer {
  editor.set({ note: undefined });
  return new Promise((resolve) => {
    changeDraft(circuit, steps, label, (outcome) => resolve(revisionWith(circuit, outcome))).catch((cause: unknown) =>
      resolve(refused(circuit, steps, label, toFailure(cause))),
    );
  });
}

/** Nothing when the circuit looks as before, because then no new picture will come. */
const revisionWith = (circuit: CircuitId, { changed, revision }: ChangeOutcome): number | undefined =>
  changed.some((item) => item.type === "circuit" && item.id === circuit) ? revision : undefined;

/** Says why. If two named nets would become one, the user can say which name stays, and it is tried again. */
async function refused(circuit: CircuitId, steps: CircuitStep[], label: string, failure: Failure): Answer {
  const names = namesInQuestion(circuit, failure);
  if (!names) {
    tellOverPage(circuit, failure);
    return undefined;
  }
  const again = await withOneName(circuit, steps, names);
  return again && change(circuit, again, label);
}
