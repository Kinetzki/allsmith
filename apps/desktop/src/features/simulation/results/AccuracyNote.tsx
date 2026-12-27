import type { Runs } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";

interface AccuracyNoteProps {
  /** So many runs could only be calculated with a coarser accuracy. */
  lessExact: number | undefined;
  runs: Runs | undefined;
}

/** That the simulator could not be as exact as usual (A438). */
export function AccuracyNote({ lessExact, runs }: AccuracyNoteProps) {
  if (!lessExact) return null;
  return (
    <p className="sm-note">
      <Icon name="warning" size={14} />
      <span>
        {runs ? `In ${lessExact} of ${runs.done} runs the` : "The"} simulator gave up with its usual accuracy and
        calculated again with a coarser one. Quick changes at small capacitances or with small signals can be less
        exact.
      </span>
    </p>
  );
}
