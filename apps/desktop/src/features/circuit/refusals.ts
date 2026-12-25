import type { CircuitEdit, CircuitId, CircuitStep } from "../../shared/contract";
import { netNames } from "../../shared/flat/netNames";
import type { Failure } from "../../shared/ipc/failure";
import { session } from "../../shared/state/session";
import { isOpenDocument } from "../../shared/state/workspace";
import { editor, type JoinQuestion } from "./editor";
import { type JoinedNames, joining, namesToJoin } from "./model/joining";

/** Says over the page why something was refused, or where developers look when the page is closed by now. */
export function tellOverPage(circuit: CircuitId, failure: Failure): void {
  if (isOpenDocument(circuit)) editor.set({ note: failure.message });
  else console.error("A change of a circuit that is closed by now has failed.", failure);
}

/** The names of two nets that a change would have joined, as long as somebody can be asked which one stays. */
export const namesInQuestion = (circuit: CircuitId, failure: Failure): JoinedNames | undefined =>
  isOpenDocument(circuit) ? namesToJoin(failure) : undefined;

/** Asks which name stays. Resolves to the same change for that name, or to nothing when the user would rather not. */
export async function withOneName<S extends CircuitStep | CircuitEdit>(
  circuit: CircuitId,
  steps: S[],
  names: JoinedNames,
): Promise<S[] | undefined> {
  const kept = await askWhichStays(names);
  return kept === undefined ? undefined : joining(steps, names, kept, namesIn(circuit));
}

const askWhichStays = (names: JoinedNames): Promise<string | undefined> =>
  new Promise((resolve) => {
    const question: JoinQuestion = {
      names,
      answer: (kept) => {
        editor.set(({ questions }) => ({ questions: questions.filter((other) => other !== question) }));
        resolve(kept);
      },
    };
    editor.set(({ questions }) => ({ questions: [...questions, question] }));
  });

function namesIn(id: CircuitId): string[] {
  const project = session.get().snapshot?.project;
  const circuit = project?.circuits.find((candidate) => candidate.id === id);
  return project && circuit ? netNames(project, circuit) : [];
}
