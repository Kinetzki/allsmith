import type { CheckedItem, Problem } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { markOrigin, useItemSelection } from "../../../shared/state/itemSelection";
import { Acceptable, Accepted } from "./Acceptance";
import type { ListedProblem } from "./sorting";

/** What only the document with the problems knows. */
export interface ProblemGuide {
  /** Where a problem is, in the words that its document uses. Nothing when it is at no single place. */
  placeOf(problem: Problem): string | undefined;
  /** Selects the items of a problem and brings its place into view. */
  onShow(problem: Problem): void;
}

interface ProblemRowProps extends ProblemGuide {
  item: CheckedItem;
  listed: ListedProblem;
}

/** One problem, with what can be done about it below. A click leads to it. */
export function ProblemRow({ item, listed: { key, problem }, placeOf, onShow }: ProblemRowProps) {
  const isChosen = useItemSelection(({ origin }) => origin === key);
  const place = placeOf(problem);
  return (
    <li className="pn-problem">
      <button
        type="button"
        aria-current={isChosen}
        onClick={() => {
          onShow(problem);
          markOrigin(key);
        }}
      >
        <span>{sentence(problem.text)}</span>
        {place && <span className="pn-problem-place">{place}</span>}
      </button>
      {problem.note === null ? (
        <Acceptable item={item} problem={problem} isOffered={isChosen} />
      ) : (
        <Accepted item={item} problem={problem} />
      )}
    </li>
  );
}
