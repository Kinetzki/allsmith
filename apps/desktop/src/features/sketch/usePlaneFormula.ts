import { useState } from "react";

import type { Feature, PlaneRef } from "../../shared/contract";
import { following, type FormulaSlot } from "../../shared/formula/following";
import { useProject } from "../../shared/state/session";

const PLACE = "sketch.plane.offset";

interface PlaneFormula {
  /** With what the formula gives for its offset. */
  plane: PlaneRef | undefined;
  formulas: Record<string, string>;
  slot: FormulaSlot;
}

/** Lets the offset of a sketch's plane follow a formula, such as the one that it `had`. */
export function usePlaneFormula(chosen: PlaneRef | undefined, had: Feature["formulas"]): PlaneFormula {
  const numbers = useProject()?.numbers ?? [];
  const [text, setText] = useState(had?.[PLACE]);
  const { fields, formulas } = following({ sketch: { plane: chosen } }, { [PLACE]: text }, numbers);
  return { plane: fields.sketch.plane, formulas, slot: { text, numbers, onChange: setText } };
}
