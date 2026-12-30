import "./boxes.css";

import type { Footprint, Project } from "../contract";
import { reachOf } from "../model/usage";
import { useIsThere } from "../state/useIsThere";
import { Button, ErrorNote, OptionalLengthProperty } from "../ui";
import { forgetLostRefusal, setHeight, useLostRefusal } from "./heights";

/** How far a component stands out from its board, which can be entered wherever it has a simple body. */
export function HeightField({ project, footprint }: { project: Project; footprint: Footprint }) {
  const isThere = useIsThere();
  return (
    <OptionalLengthProperty
      label="Height"
      units={project.units}
      value={footprint.height}
      placeholder="Not known"
      hint={reachOf(project, footprint)}
      send={(height) => setHeight(footprint, height, isThere)}
    />
  );
}

/** A refusal has no field to stand at once something else is selected, but nobody should miss it. */
export function LostRefusal() {
  const refusal = useLostRefusal();
  if (refusal === null) return null;
  return (
    <div className="bx-lost">
      <ErrorNote>{refusal}</ErrorNote>
      <Button onClick={forgetLostRefusal}>Dismiss</Button>
    </div>
  );
}
