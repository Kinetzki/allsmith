import type { CircuitEdit, CircuitStep } from "../../../shared/contract";
import type { Failure } from "../../../shared/ipc/failure";

/** Of two nets that would become one (A118). */
export type JoinedNames = [first: string, second: string];

/** Which names a refusal is about, if that was the reason. */
export function namesToJoin({ code, details }: Failure): JoinedNames | undefined {
  if (code !== "NETS_WOULD_JOIN" || typeof details !== "object" || details === null || !("names" in details)) return;
  const [first, second]: unknown[] = Array.isArray(details.names) ? details.names : [];
  return typeof first === "string" && typeof second === "string" ? [first, second] : undefined;
}

/**
 * The same steps for one net that keeps the name `kept`. `known` are the names that the circuit has already. The
 * other name may only have come with the steps, and then there is nothing to rename in the circuit.
 */
export function joining<S extends CircuitStep | CircuitEdit>(
  steps: S[],
  names: JoinedNames,
  kept: string,
  known: string[],
): S[] {
  const other = names[0] === kept ? names[1] : names[0];
  const renamed = steps.map((step) => withName(step, other, kept));
  const isNew = !known.includes(other) && renamed.some((step, index) => step !== steps[index]);
  const own = renamed.filter((step) => step.type !== "rename_net" || step.from !== step.to);
  // Renaming is called the same among the steps and among the edits.
  return isNew ? own : [{ type: "rename_net", from: other, to: kept, joins: true } as S, ...own];
}

function withName<S extends CircuitStep | CircuitEdit>(step: S, other: string, kept: string): S {
  const renamed = (name: string) => (name === other ? kept : name);
  const named = <T extends { net: string | null }>(items: T[]): T[] =>
    items.map((item) => (item.net === other ? { ...item, net: kept } : item));
  const isMeant = (items: { net: string | null }[]) => items.some(({ net }) => net === other);
  switch (step.type) {
    case "connect":
      return step.net === other ? { ...step, net: kept } : step;
    case "rename_net":
      return { ...step, from: renamed(step.from), to: renamed(step.to) };
    case "add_labels":
      return isMeant(step.labels) ? { ...step, labels: named(step.labels) } : step;
    case "add_supplies":
      return isMeant(step.supplies) ? { ...step, supplies: named(step.supplies) } : step;
    case "draw":
      return isMeant([...step.labels, ...step.supplies])
        ? { ...step, labels: named(step.labels), supplies: named(step.supplies) }
        : step;
    default:
      return step;
  }
}
