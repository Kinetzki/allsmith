import { useEffect } from "react";

import { CircuitPane, CircuitPanel, CircuitToolbar, placeOfProblem, showProblem } from "../../features/circuit";
import { CheckedPanel, openTab } from "../../features/panels";
import type { Circuit, Project } from "../../shared/contract";
import { onDetailsWanted } from "../../shared/state/detailsRequest";
import { Layout } from "./Layout";

export function CircuitWorkspace({ project, circuit }: { project: Project; circuit: Circuit }) {
  useEffect(() => onDetailsWanted(() => openTab("details")), []);
  return (
    <Layout
      toolbar={<CircuitToolbar project={project} circuit={circuit} />}
      main={<CircuitPane project={project} circuit={circuit} />}
      panel={
        <CheckedPanel
          item={{ type: "circuit", id: circuit.id }}
          placeOf={(problem) => placeOfProblem(circuit, problem)}
          onShow={(problem) => showProblem(project, circuit, problem)}
        >
          <CircuitPanel project={project} circuit={circuit} />
        </CheckedPanel>
      }
    />
  );
}
