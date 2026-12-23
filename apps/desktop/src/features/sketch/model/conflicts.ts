import type { Sketch } from "../../../shared/contract";
import type { Failure } from "../../../shared/ipc/failure";

/** The sketch's constraints that a refused change names in its details. */
export function conflictingConstraints(failure: Failure, sketch: Sketch): string[] {
  if (failure.code !== "SKETCH_CONFLICT") return [];
  const named = new Set(textsIn(failure.details));
  return sketch.constraints.map(({ id }) => id).filter((id) => named.has(id));
}

function textsIn(value: unknown): string[] {
  if (typeof value === "string") return [value];
  return typeof value === "object" && value !== null ? Object.values(value).flatMap(textsIn) : [];
}
