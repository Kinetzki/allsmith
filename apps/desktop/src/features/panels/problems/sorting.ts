import type { Problem } from "../../../shared/contract";

export interface ListedProblem {
  /** Tells it from all others, and stays the same as long as the same items break the same rule. */
  key: string;
  problem: Problem;
}

/** Everything that breaks one rule. */
export interface BrokenRule {
  rule: string;
  title: string;
  problems: ListedProblem[];
}

interface SortedProblems {
  errors: BrokenRule[];
  warnings: BrokenRule[];
  /** With what the user decided to live with, whether it would be an error or a warning. */
  accepted: BrokenRule[];
}

/** Rules and problems keep the order in which the app names them. */
export function sortProblems(problems: Problem[]): SortedProblems {
  const listed = withKeys(problems);
  const open = listed.filter(({ problem }) => problem.note === null);
  return {
    errors: byRule(open.filter(({ problem }) => problem.severity === "error")),
    warnings: byRule(open.filter(({ problem }) => problem.severity === "warning")),
    accepted: byRule(listed.filter(({ problem }) => problem.note !== null)),
  };
}

/** The same items can break a rule at several places, such as the loose pieces of one copper area. */
function withKeys(problems: Problem[]): ListedProblem[] {
  const times = new Map<string, number>();
  return problems.map((problem) => {
    const name = JSON.stringify([problem.rule, problem.items]);
    const time = times.get(name) ?? 0;
    times.set(name, time + 1);
    return { key: `${time} ${name}`, problem };
  });
}

function byRule(listed: ListedProblem[]): BrokenRule[] {
  const rules = new Map<string, BrokenRule>();
  for (const entry of listed) {
    const { rule, title } = entry.problem;
    const broken = rules.get(rule) ?? { rule, title, problems: [] };
    broken.problems.push(entry);
    rules.set(rule, broken);
  }
  return [...rules.values()];
}
