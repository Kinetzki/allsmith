import { useState } from "react";

import type { FeatureKind, PartId } from "../../shared/contract";
import { refuseCurved } from "../../shared/fields/FaceField";
import { isCompletePlane, type PlaneDraft, PlaneField, refusedPlane } from "../../shared/fields/PlaneField";
import { withFormulas } from "../../shared/formula/following";
import { newId } from "../../shared/model/ids";
import { selectFeature, selection } from "../../shared/state/selection";
import { apply } from "../../shared/state/session";
import { endTask, startTask, workspace } from "../../shared/state/workspace";
import { Button, ErrorNote, Section, useAction } from "../../shared/ui";
import { usePlaneEntry } from "./usePlaneEntry";

/** Asks for the plane of a new sketch and opens it. */
export function NewSketchPanel({ part }: { part: PartId }) {
  const [chosen, choose] = useState<PlaneDraft>(initialPlane);
  const { plane, formulas, field } = usePlaneEntry({ part }, chosen, undefined);
  const { busy, failure, run } = useAction();
  const refused = refusedPlane(failure);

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
        <PlaneField label="Plane" {...field} {...refused} onChange={choose} />
        {failure && !refused.error && <ErrorNote>{failure.message}</ErrorNote>}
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

function initialPlane(): PlaneDraft {
  const [shape] = selection.get().shapes;
  if (!shape || refuseCurved(shape)) return { type: "xy", offset: 0 };
  return { type: "face", face: shape.info.reference, offset: 0 };
}
