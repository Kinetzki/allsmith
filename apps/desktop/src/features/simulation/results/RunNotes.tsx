import type { ReactNode } from "react";

import type { ChangedValue, Runs, Tolerated } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { sentence, toFailure } from "../../../shared/ipc/failure";
import { formatQuantity } from "../../../shared/units/quantity";
import { groupedBy } from "../curves/lines";

/** How many runs there were, why some have failed, and how far one can rely on tolerances that were tried. */
export function RunNotes({ runs, wasStopped }: { runs: Runs; wasStopped: boolean }) {
  const { done, of, failed, tolerances } = runs;
  return (
    <>
      {wasStopped && (
        <Doubt>
          <p>{`Stopped after ${done} of ${of} runs.`}</p>
        </Doubt>
      )}
      {failed > 0 && (
        <Doubt>
          <p>{`${failed} of ${done} runs failed.`}</p>
          <Failures runs={runs} />
        </Doubt>
      )}
      {tolerances && <Proof tolerances={tolerances} />}
    </>
  );
}

const Doubt = ({ children }: { children: ReactNode }) => (
  <div className="sm-note">
    <Icon name="warning" size={14} />
    <div>{children}</div>
  </div>
);

/** For each reason, the runs that failed because of it. */
function Failures({ runs: { failed, failures, tolerances } }: { runs: Runs }) {
  const byReason = groupedBy(failures, ({ error }) => sentence(toFailure(error).message));
  return (
    <>
      {[...byReason].map(([reason, runs]) => (
        <div key={reason}>
          <p>{reason}</p>
          <ul className="sm-failures">
            {runs.map(({ run, changed }) => (
              <li key={run}>{tolerances ? `Run ${run}: ${inWords(changed)}` : inWords(changed)}</li>
            ))}
          </ul>
        </div>
      ))}
      {failed > failures.length && <p>{`These are the first ${failures.length}.`}</p>}
    </>
  );
}

const inWords = (changed: ChangedValue[]): string =>
  changed
    .map(({ name, value, unit }) => `${name === "temperature" ? "at" : name} ${formatQuantity(value, unit)}`)
    .join(", ");

/** Which values took part, and that nobody may take this for a guarantee (A316). */
function Proof({ tolerances: { with: varied, without, influences } }: { tolerances: Tolerated }) {
  // Only "extremes" finds out what each part does.
  const areExtremes = influences.length > 0;
  return (
    <div className="sm-note sm-proof">
      <p>
        {varied === 1 ? "1 value was varied within its tolerance." : `${varied} values were varied within tolerances.`}
        {without === 1 && " 1 part has no tolerance and stayed as drawn."}
        {without > 1 && ` ${without} parts have no tolerance and stayed as drawn.`}
      </p>
      <p>
        {areExtremes
          ? "This is no proof. With values in between, or together in another way, it can still come out worse."
          : "This is no proof. The worst values need not be among those that were tried."}
      </p>
    </div>
  );
}
