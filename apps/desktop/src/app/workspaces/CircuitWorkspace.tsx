import { useEffect } from "react";

import { CircuitPane, CircuitPanel, CircuitToolbar, CircuitTree, placeOfProblem, showProblem } from "../../features/circuit";
import { CheckedPanel, openTab } from "../../features/panels";
import type { Circuit, Project } from "../../shared/contract";
import { onDetailsWanted } from "../../shared/state/detailsRequest";
import type { Contents } from "./Layout";

interface CircuitProps {
  project: Project;
  circuit: Circuit;
}

export const circuitContents = (project: Project, circuit: Circuit): Contents => ({
  toolbar: <CircuitToolbar project={project} circuit={circuit} />,
  tree: <CircuitTree project={project} circuit={circuit} />,
  main: <CircuitPane project={project} circuit={circuit} />,
  panel: <CheckedCircuitPanel project={project} circuit={circuit} />,
});

function CheckedCircuitPanel({ project, circuit }: CircuitProps) {
  useEffect(() => onDetailsWanted(() => openTab("details")), []);
  return (
    <CheckedPanel
      item={{ type: "circuit", id: circuit.id }}
      placeOf={(problem) => placeOfProblem(circuit, problem)}
      onShow={(problem) => showProblem(project, circuit, problem)}
    >
      <CircuitPanel project={project} circuit={circuit} />
    </CheckedPanel>
  );
}
