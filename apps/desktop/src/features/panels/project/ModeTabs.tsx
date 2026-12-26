import "./modes.css";

import type { ProblemCounts } from "../../../shared/contract";
import { type Mode, MODES } from "../../../shared/model/projectItems";
import { useAllProblemCounts } from "../../../shared/state/problemCounts";
import { openMode, useMode } from "../../../shared/state/workspace";
import { Amount, amountsInWords } from "../problems/Amount";
import { KINDS } from "./kinds";

/** Turns the whole window to one kind of document. Tells of problems in the others, whose lists are out of sight. */
export function ModeTabs() {
  const open = useMode();
  const counts = useAllProblemCounts();
  return (
    <nav className="pn-modes" aria-label="Modes">
      {MODES.map((mode) => {
        const { title } = KINDS[mode];
        const { errors, warnings } = totalOf(counts, mode);
        const words = amountsInWords({ errors, warnings });
        return (
          <button
            key={mode}
            type="button"
            title={words || undefined}
            aria-label={words ? `${title}, ${words}` : undefined}
            aria-current={mode === open && "page"}
            onClick={() => openMode(mode)}
          >
            {title}
            {errors > 0 ? (
              <Amount severity="error" amount={errors} />
            ) : (
              warnings > 0 && <Amount severity="warning" amount={warnings} />
            )}
          </button>
        );
      })}
    </nav>
  );
}

function totalOf(counts: ProblemCounts[], mode: Mode) {
  const ofMode = counts.filter(({ item }) => item.type === mode);
  return {
    errors: ofMode.reduce((sum, { errors }) => sum + errors, 0),
    warnings: ofMode.reduce((sum, { warnings }) => sum + warnings, 0),
  };
}
