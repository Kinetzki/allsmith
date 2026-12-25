import type { Board, CheckedItem, Circuit, Command, Problem, ProblemCounts, Project } from "../shared/contract";
import { find } from "./lists";
import { refusal } from "./refusal";

type Accepted = Circuit["accepted"][number];
type Meant = Pick<Problem, "rule" | "items">;

/** A problem is known by its rule and its items, whatever their order. */
const isAbout = (one: Meant, other: Meant): boolean =>
  one.rule === other.rule && one.items.length === other.items.length && one.items.every((item) => other.items.includes(item));

const documentOf = ({ circuits, boards }: Project, { type, id }: CheckedItem): Circuit | Board =>
  type === "circuit" ? find(circuits, id) : find(boards, id);

/** Those that were prepared for a circuit or board, errors first, with the notes of what the user accepted. */
export function listProblems(project: Project, prepared: Map<string, Problem[]>, item: CheckedItem): Problem[] {
  const { accepted } = documentOf(project, item);
  const noted = (prepared.get(item.id) ?? []).map((problem) => ({
    ...problem,
    note: accepted.find((one) => isAbout(one, problem))?.note ?? null,
  }));
  return noted.toSorted((a, b) => Number(b.severity === "error") - Number(a.severity === "error"));
}

export const isError = ({ note, severity }: Problem): boolean => note === null && severity === "error";

export const countProblems = (problems: Problem[]): Pick<ProblemCounts, "errors" | "warnings" | "accepted"> => ({
  errors: problems.filter(isError).length,
  warnings: problems.filter(({ note, severity }) => note === null && severity === "warning").length,
  accepted: problems.filter(({ note }) => note !== null).length,
});

/** The change by which the documents remember that the user lives with a problem. */
export function acceptance(item: CheckedItem, problems: Problem[], meant: Meant, note: string): Command {
  if (!problems.some((problem) => isAbout(problem, meant))) throw refusal("NOT_FOUND", "this problem no longer exists");
  if (!note.trim()) throw refusal("INVALID_ARGS", "note: must not be empty", { field: "note" });
  const problem: Accepted = { rule: meant.rule, items: meant.items.toSorted(), looks: "", note };
  return edit(item, { type: "accept_problem", problem });
}

export const withdrawal = (item: CheckedItem, { rule, items }: Meant): Command =>
  edit(item, { type: "take_back_accepted", rule, items });

type Decision =
  | { type: "accept_problem"; problem: Accepted }
  | { type: "take_back_accepted"; rule: string; items: string[] };

const edit = ({ type, id }: CheckedItem, decision: Decision): Command =>
  type === "circuit"
    ? { type: "edit_circuit", circuit: id, edits: [decision] }
    : { type: "edit_board", board: id, edits: [decision] };

/** Carries out what the user decided about a problem. A new note takes the place of the old one. */
export function decide(document: Circuit | Board, decision: Decision): void {
  const meant = decision.type === "accept_problem" ? decision.problem : decision;
  const others = document.accepted.filter((one) => !isAbout(one, meant));
  if (decision.type === "accept_problem") document.accepted = [...others, decision.problem];
  else if (others.length < document.accepted.length) document.accepted = others;
  else throw refusal("NOT_FOUND", "this problem is not accepted");
}
