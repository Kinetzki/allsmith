import { Fragment, useState } from "react";

import type { Circuit } from "../../shared/contract";
import { Icon } from "../../shared/icons/Icon";
import { showSimulation } from "../../shared/state/simulationPanel";
import { ErrorNote, IconButton } from "../../shared/ui";
import type { ExportCurves } from "./results/ExportMenu";
import { Result } from "./results/Result";
import { ResultBasis, type WayBack } from "./results/ResultBasis";
import { useIsCurrent, useResults } from "./results/useResults";
import { showForm, useChosenSetup, useIsFormOpen } from "./setup/chosen";
import { useKeptRefusal } from "./setup/lateRefusals";
import { RunControl } from "./setup/RunControl";
import { DeleteSetup, FirstSetup, SetupChoice } from "./setup/SetupChoice";
import { SetupForm } from "./setup/SetupForm";

interface SimulationPanelProps {
  circuit: Circuit;
  show: WayBack;
  onExport: ExportCurves;
}

/** Makes and runs the test setups of a circuit and shows what came out. Nothing runs by itself (D75). */
export function SimulationPanel({ circuit, show, onExport }: SimulationPanelProps) {
  const saved = useChosenSetup(circuit);
  const isFormOpen = useIsFormOpen(circuit.id);
  const refusal = useKeptRefusal(circuit, saved?.id);
  const reply = useResults(circuit.id, saved?.id);
  const isCurrent = useIsCurrent(reply);
  const { value: results, failure } = reply ?? {};
  const latest = results?.latest;
  const [exportPlace, setExportPlace] = useState<Element | null>(null);
  return (
    <section className="sm-panel" aria-label="Simulation">
      <header className="sm-header">
        {saved && (
          <>
            <SetupChoice circuit={circuit} chosen={saved} />
            <IconButton
              icon="edit"
              label="Change the test setup"
              active={isFormOpen}
              onClick={() => showForm(circuit.id, !isFormOpen)}
            />
            <Fragment key={saved.id}>
              <DeleteSetup circuit={circuit} saved={saved} />
              <RunControl circuit={circuit} saved={saved} />
            </Fragment>
          </>
        )}
        {refusal && <ErrorNote>{refusal}</ErrorNote>}
        {latest && (
          <ResultBasis basis={latest.rests_on} unread={latest.runs?.tolerances?.unreadable ?? []} show={show} />
        )}
        {latest?.actor === "agent" && (
          <p className="sm-mark">
            <Icon name="agent" size={14} />
            Result of an agent
          </p>
        )}
        {results?.isOutdated && (
          <p className="sm-mark sm-outdated" title="The circuit or the test setup was changed after this simulation.">
            <Icon name="warning" size={14} />
            <span role="status">Outdated</span>
          </p>
        )}
        <div className="sm-end">
          <div ref={setExportPlace} />
          <IconButton icon="close" label="Close the simulation" onClick={() => showSimulation(circuit.id, false)} />
        </div>
      </header>
      {saved ? (
        <div className="sm-body">
          {isFormOpen && <SetupForm key={saved.id} circuit={circuit} saved={saved} />}
          <div className="sm-results">
            {failure && <ErrorNote>The last result could not be read. {failure.message}</ErrorNote>}
            {latest && (
              <Result
                key={saved.id}
                {...{ circuit, saved, latest, isCurrent, exportPlace, onExport }}
                before={results.before}
              />
            )}
            {results && !latest && <p className="ui-empty">This test setup has no result yet.</p>}
          </div>
        </div>
      ) : (
        <FirstSetup circuit={circuit} />
      )}
    </section>
  );
}
