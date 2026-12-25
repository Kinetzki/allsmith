import { useEffect, useRef } from "react";

import type { Footprint, Project } from "../../../shared/contract";
import { usersOf } from "../../../shared/model/usage";
import { Button, ErrorNote, OptionalLengthProperty } from "../../../shared/ui";
import { forgetLostRefusal, setHeight, useLostRefusal } from "./heights";

/** How far a component stands out from its board, which can be entered wherever a box stands in for it. */
export function HeightField({ project, footprint }: { project: Project; footprint: Footprint }) {
  const uses = usersOf(project, { type: "footprint", id: footprint.id }).amount;
  const isThere = useRef(false);
  useEffect(() => {
    isThere.current = true;
    return () => void (isThere.current = false);
  }, []);
  return (
    <OptionalLengthProperty
      label="Height"
      units={project.units}
      value={footprint.height}
      placeholder="Not known"
      hint={uses > 1 ? `For ${uses === 2 ? "both" : `all ${uses}`} with this footprint.` : "For this component only."}
      send={(height) => setHeight(footprint, height, () => isThere.current)}
    />
  );
}

/** A refusal has no field to stand at once something else is selected, but nobody should miss it. */
export function LostRefusal() {
  const refusal = useLostRefusal();
  if (refusal === null) return null;
  return (
    <div className="pn-form">
      <ErrorNote>{refusal}</ErrorNote>
      <div className="pn-buttons">
        <Button onClick={forgetLostRefusal}>Dismiss</Button>
      </div>
    </div>
  );
}
