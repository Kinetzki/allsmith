import { useEffect } from "react";

import type { Circuit, Measured, SavedSetup } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useIsActivePane } from "../../../shared/state/pane";
import { onPointedOut } from "../../../shared/state/simulationPanel";
import { Curves } from "../curves/Curves";
import { usePicks } from "../curves/usePicks";
import { useSeveral } from "../curves/useSeveral";
import { AccuracyNote } from "./AccuracyNote";
import { AtRestNote } from "./AtRestNote";
import { type ExportCurves, ExportMenu } from "./ExportMenu";
import { Measurements } from "./Measurements";
import { MissingCurrent } from "./MissingCurrent";
import { RunNotes } from "./RunNotes";
import { Spreads } from "./Spreads";
import type { Finished } from "./useResults";

interface ResultProps {
  circuit: Circuit;
  saved: SavedSetup;
  latest: Finished;
  /** Whether the circuit and the test setup still are as they were simulated. */
  isCurrent: boolean;
  before: Finished | undefined;
  /** Where there is room for the export. */
  exportPlace: Element | null;
  onExport: ExportCurves;
}

const NONE: Measured[] = [];

/** What came out of a simulation: curves, measurements, and how far they can be relied on. */
export function Result({ circuit, saved, latest, isCurrent, before, exportPlace, onExport }: ResultProps) {
  const { zero, held, nothing_to_simulate: idle } = latest.rests_on;
  const { runs, measurements = NONE } = latest;
  const several = useSeveral(runs, measurements);
  // With several runs on either side, nobody could tell which line belongs to which.
  const isComparable = !runs && !before?.runs;
  const { picked, toggle } = usePicks(circuit, saved, { job: latest.job, zero, isCurrent });
  const isActive = useIsActivePane();
  useEffect(
    () => (isActive ? onPointedOut((place) => toggle("pin" in place ? { current: place.pin } : place)) : undefined),
    [isActive, toggle],
  );
  return (
    <Curves
      ask={backend.simulation.curves}
      job={latest.job}
      before={isComparable ? before?.job : undefined}
      {...{ several, picked, held }}
      onTakeAway={toggle}
      explain={(of) => "current" in of && <MissingCurrent pin={of.current} result={latest} {...{ circuit, saved }} />}
      offer={(seen) => exportPlace && <ExportMenu {...seen} place={exportPlace} onExport={onExport} />}
    >
      <AtRestNote found={latest.at_rest} />
      <AccuracyNote lessExact={latest.less_exact} runs={runs} />
      {runs && <RunNotes runs={runs} wasStopped={latest.state === "stopped"} />}
      {runs && several ? (
        <Spreads {...{ measurements, runs, several }} />
      ) : (
        <Measurements measurements={measurements} />
      )}
      {idle > 0 && (
        <p className="sm-note">
          {idle === 1 ? "1 part has" : `${idle} parts have`} nothing to simulate, such as a connector.
        </p>
      )}
    </Curves>
  );
}
