import { useEffect, useState } from "react";

import { Icon } from "../../../shared/icons/Icon";
import { connectionsInWords } from "../../../shared/model/routing";
import { stopRouting, useRouting } from "../../../shared/state/routing";
import { Button, ErrorNote, type Fact, Facts, useAction } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";

/** How far the router is. Nobody knows when it will be done, so nothing here promises an end. */
export function RouterProgress() {
  const { report, startedAt, openAtStart, isStopping } = useRouting((state) => state);
  const time = useTimeSince(startedAt);
  const { failure, run } = useAction();
  if (!report) return null;
  const { state, rounds, open_connections: open, unplaced } = report;
  const isAgent = report.actor === "agent";
  const isApplying = state === "applying";
  const round = String(isApplying ? rounds : rounds + 1);
  const left = openAtStart === null ? connectionsInWords(open) : `${open} of ${connectionsInWords(openAtStart)}`;
  const facts: Fact[] = [["Round", round], ["Still open", left], ...(time ? [["Time", time] satisfies Fact] : [])];
  return (
    <section className="bd-options bd-router" aria-label="Router">
      <p role="status">
        {isAgent && <Icon name="agent" size={14} />}
        <strong>{isAgent ? "An agent is routing this board." : "The router is working on this board."}</strong>
      </p>
      {isAgent ? <p>{`Round ${round}, still open: ${left}`}</p> : <Facts facts={facts} />}
      {!isAgent && unplaced.length > 0 && (
        <p title={unplaced.join(", ")}>Left out without a place: {namesInWords(unplaced)}.</p>
      )}
      <p>
        {isApplying
          ? "The result comes onto the board now."
          : "Until it is done, the board cannot be changed. Stop keeps what is routed."}
      </p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="bd-choices">
        <Button disabled={isStopping || isApplying} onClick={() => void run(stopRouting)}>
          {isStopping ? "Stopping…" : "Stop"}
        </Button>
      </div>
    </section>
  );
}

/** In minutes and seconds, counted on while it is shown. */
function useTimeSince(start: number | null): string | undefined {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  if (start === null) return undefined;
  const seconds = Math.max(0, Math.floor((now - start) / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
