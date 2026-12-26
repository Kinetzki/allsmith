import { useMemo } from "react";

import type { Circuit, Project } from "../../shared/contract";
import { ComponentList } from "../../shared/flat/ComponentList";
import { useItemSelection } from "../../shared/state/itemSelection";
import { useRoutedBoard } from "../../shared/state/routing";
import { componentsAmong, listedComponents, showComponent } from "./model/components";
import { useOpenPage } from "./pages/openPage";

/** The components of the whole circuit, on whichever page they stand. */
export function CircuitTree({ project, circuit }: { project: Project; circuit: Circuit }) {
  const page = useOpenPage(circuit);
  const components = useMemo(() => listedComponents(circuit), [circuit]);
  const items = useItemSelection((state) => state.selected);
  const selected = useMemo(() => new Set(componentsAmong(circuit, items).map(({ id }) => id)), [circuit, items]);
  const isLocked = useRoutedBoard({ type: "circuit", id: circuit.id }) !== undefined;
  return (
    <ComponentList
      components={components}
      isLocked={isLocked}
      isSelected={(id) => selected.has(id)}
      onChoose={(id) => page && showComponent(project, circuit, page, id)}
    />
  );
}
