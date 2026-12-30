import { useState } from "react";

import type { Feature, FeatureId, PartId } from "../../shared/contract";
import type { PlaneDraft } from "../../shared/fields/PlaneField";
import { following, type Formulas, type FormulaSlot } from "../../shared/formula/following";
import { useProject, useSession } from "../../shared/state/session";

interface PlaneOwner {
  part: PartId;
  /** Undefined while the sketch is new. */
  feature?: FeatureId;
}

/** What the field for the plane of a sketch shows. Its numbers can follow formulas, such as those that the sketch `had`. */
export function usePlaneEntry({ part, feature }: PlaneOwner, chosen: PlaneDraft, had: Feature["formulas"]) {
  const project = useProject();
  const points = useSession(({ snapshot }) => snapshot?.parts[part]?.sketch_points);
  const [texts, setTexts] = useState<Formulas>(had ?? {});
  const numbers = project?.numbers ?? [];
  const { fields, formulas } = following({ sketch: { plane: chosen } }, texts, numbers);
  const { plane } = fields.sketch;

  const steps = project?.parts.find(({ id }) => id === part)?.features ?? [];
  const own = steps.findIndex(({ id }) => id === feature);
  const earlier = own < 0 ? steps : steps.slice(0, own);
  const formulaAt = (number: string): FormulaSlot => {
    const place = `sketch.plane.${number}`;
    const onChange = (text: string | undefined) => setTexts((others) => ({ ...others, [place]: text }));
    return { text: texts[place], numbers, onChange };
  };
  return { plane, formulas, field: { value: plane, units: project?.units ?? "millimeters", earlier, points, formulaAt } };
}
