import type { Problem, ProblemCounts } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { countsInWords } from "../../../shared/units/count";

/** How many errors or warnings there are, as a coloured sign with its number. */
export function Amount({ severity, amount }: { severity: Problem["severity"]; amount: number }) {
  return (
    <span className={`pn-amount pn-${severity}`}>
      <Icon name={severity} size={14} />
      {amount}
    </span>
  );
}

/** Such as `3 errors, 2 warnings`. Empty when nothing is wrong. */
export const amountsInWords = ({ errors, warnings }: Pick<ProblemCounts, "errors" | "warnings">): string =>
  countsInWords([
    [errors, "error"],
    [warnings, "warning"],
  ]);
