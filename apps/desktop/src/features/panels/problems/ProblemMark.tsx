import type { CheckedItem } from "../../../shared/contract";
import { useProblemCounts } from "../../../shared/state/problemCounts";
import { Amount, amountsInWords } from "./Amount";
import { openProblems } from "./openTab";

/** Stands beside the name of a circuit or board as long as something is wrong with it, and leads to the list. */
export function ProblemMark({ item, name }: { item: CheckedItem; name: string }) {
  const counts = useProblemCounts(item.id);
  const words = counts && amountsInWords(counts);
  if (!words) return null;
  const { errors, warnings } = counts;
  return (
    <button
      type="button"
      className="pn-mark"
      title={words}
      aria-label={`${words} in ${name}`}
      onClick={() => openProblems(item)}
    >
      {errors > 0 ? <Amount severity="error" amount={errors} /> : <Amount severity="warning" amount={warnings} />}
    </button>
  );
}
