import { useMemo } from "react";

import type { Component } from "../../../shared/contract";
import { commonTo } from "../../../shared/model/commonTo";
import { askForPart } from "../../../shared/state/partRequest";
import { Button, TextProperty } from "../../../shared/ui";
import { correct, correctExactly } from "../corrections";
import { withFootprint } from "../model/edits";
import { copyCalled, footprintOf, isLibraryRef, knownFootprints } from "../model/footprints";
import type { OpenPage } from "../model/open";

/** The footprint of one component, or of several that get the same. */
export function FootprintProperty({ open, components }: { open: OpenPage; components: Component[] }) {
  const { project, circuit } = open;
  const suggestions = useMemo(() => knownFootprints(project), [project]);
  const isLost = components.some((component) => component.footprint !== null && !footprintOf(project, component));

  const send = async (name: string) => {
    const copy = name ? copyCalled(project, name) : undefined;
    if (!name) return correctExactly(circuit.id, withFootprint(components, null), "Remove footprint");
    // What the project has already does not need the library.
    if (copy) return correctExactly(circuit.id, withFootprint(components, copy.id), "Change footprint");
    if (!isLibraryRef(name)) return "Enter the library as well, such as Resistor_SMD:R_0603_1608Metric.";
    const steps = components.map(({ id }) => ({ type: "change_component", component: id, footprint: name }) as const);
    return correct(circuit.id, steps, "Change footprint");
  };

  return (
    <TextProperty
      label="Footprint"
      value={commonTo(components.map((component) => footprintOf(project, component)))}
      hint={isLost ? "Missing in this project." : undefined}
      suggestions={suggestions}
      send={send}
      chooser={(onChoose) => (
        <Button
          onClick={async () => {
            const chosen = await askForPart("footprint");
            if (chosen) onChoose(chosen.name);
          }}
        >
          Choose…
        </Button>
      )}
    />
  );
}
