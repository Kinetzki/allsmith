import { useState } from "react";

import type { FeatureKind, PartId, PlaneRef } from "../../shared/contract";
import { isCompletePlane, PlaneField, refuseCurved } from "../../shared/fields/PlaneField";
import { withFormulas } from "../../shared/formula/following";
import { newId } from "../../shared/model/ids";
import { selectFeature, selection } from "../../shared/state/selection";
import { apply, useProject } from "../../shared/state/session";
import { endTask, startTask, workspace } from "../../shared/state/workspace";
import { Button, ErrorNote, Section, useAction } from "../../shared/ui";
import { usePlaneFormula } from "./usePlaneFormula";

/** Asks for the plane of a new sketch and opens it. */
export function NewSketchPanel({ part }: { part: PartId }) {
  const units = useProject()?.units ?? "millimeters";
  const [chosen, choose] = useState<PlaneRef | undefined>(initialPlane);
  const { plane, formulas, slot } = usePlaneFormula(chosen, undefined);
  const { busy, failure, run } = useAction();

  const create = () =>
    run(async () => {
      if (!isCompletePlane(plane)) return;
      const { task } = workspace.get();
      const id = newId();
      const kind: FeatureKind = { type: "sketch", sketch: { plane, entities: [], constraints: [] } };
      const feature = { id, name: "", kind, ...withFormulas(formulas) };
      await apply([{ type: "add_feature", part, feature, after: null }]);
      if (workspace.get().task !== task) return;
      selectFeature(id);
      startTask({ type: "sketch", feature: id });
    });

  return (
    <Section title="New sketch">
      <form
        className="sk-form"
        onSubmit={(event) => {
          event.preventDefault();
          void create();
        }}
      >
        <PlaneField label="Plane" value={plane} onChange={choose} units={units} formula={slot} />
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="sk-actions">
          <Button type="submit" variant="primary" disabled={busy || !isCompletePlane(plane)}>
            Start sketch
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}

function initialPlane(): PlaneRef {
  const [shape] = selection.get().shapes;
  return shape && !refuseCurved(shape) ? { type: "face", face: shape.info.reference } : { type: "xy", offset: 0 };
}
