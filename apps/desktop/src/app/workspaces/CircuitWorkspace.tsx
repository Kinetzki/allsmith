import { useEffect } from "react";

import {
  CircuitPane,
  CircuitPanel,
  CircuitToolbar,
  CircuitTree,
  placeOfProblem,
  showProblem,
  turnToComponent,
  turnToNet,
} from "../../features/circuit";
import { CheckedPanel, openTab } from "../../features/panels";
import { SimulationPanel } from "../../features/simulation";
import type { Circuit, Project } from "../../shared/contract";
import { CounterpartContext } from "../../shared/flat/Counterpart";
import { EVERYTHING, withinReach } from "../../shared/model/paneLayout";
import { onDetailsWanted } from "../../shared/state/detailsRequest";
import { createDocumentMemory } from "../../shared/state/documentMemory";
import { useIsSimulationOpen } from "../../shared/state/simulationPanel";
import { ErrorBoundary } from "../ErrorBoundary";
import { exportCurves } from "../exchange";
import { boardFor } from "./counterparts";
import type { Contents } from "./Layout";
import { PaneDivider, percent } from "./PaneDivider";

interface CircuitProps {
  project: Project;
  circuit: Circuit;
}

export const circuitContents = (project: Project, circuit: Circuit): Contents => ({
  toolbar: <CircuitToolbar project={project} circuit={circuit} />,
  tree: <CircuitTree project={project} circuit={circuit} />,
  main: <SchematicWithSimulation project={project} circuit={circuit} />,
  panel: <CheckedCircuitPanel project={project} circuit={circuit} />,
});

const shares = createDocumentMemory<number>();
/** What the schematic gets at first of the room that it shares with the simulation. */
const USUAL_SHARE = 0.55;

/** The schematic stays the same element, because it would lose its picture and its camera otherwise. */
function SchematicWithSimulation({ project, circuit }: CircuitProps) {
  const isOpen = useIsSimulationOpen(circuit.id);
  const share = shares.useValue(circuit.id) ?? USUAL_SHARE;
  return (
    <div className="ap-stacked">
      <div style={{ height: isOpen ? percent(share) : "100%" }}>
        <CircuitPane project={project} circuit={circuit} />
      </div>
      {isOpen && (
        <>
          <div style={{ height: percent(1 - share) }}>
            <ErrorBoundary area="The simulation">
              <SimulationPanel
                circuit={circuit}
                show={{
                  toComponent: (id) => turnToComponent(project, circuit, id),
                  toNet: (net) => void turnToNet(project, circuit, net),
                }}
                onExport={exportCurves}
              />
            </ErrorBoundary>
          </div>
          <PaneDivider
            label="Divider between schematic and simulation"
            direction="column"
            share={share}
            room={EVERYTHING}
            onMove={(next) => shares.set(circuit.id, withinReach(next))}
          />
        </>
      )}
    </div>
  );
}

function CheckedCircuitPanel({ project, circuit }: CircuitProps) {
  useEffect(() => onDetailsWanted(() => openTab("details")), []);
  return (
    <CheckedPanel
      item={{ type: "circuit", id: circuit.id }}
      placeOf={(problem) => placeOfProblem(circuit, problem)}
      onShow={(problem) => showProblem(project, circuit, problem)}
    >
      <CounterpartContext value={boardFor(project, circuit)}>
        <CircuitPanel project={project} circuit={circuit} />
      </CounterpartContext>
    </CheckedPanel>
  );
}
