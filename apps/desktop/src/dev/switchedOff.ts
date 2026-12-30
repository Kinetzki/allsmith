import type { FeatureId, Part } from "../shared/contract";

/** The steps that are not built because one is switched off, each with that one. */
export function switchedOff({ features }: Part): Map<FeatureId, FeatureId> {
  const reasons = new Map<FeatureId, FeatureId>();
  let body: FeatureId | undefined;
  for (const { id, kind, off } of features) {
    const named = JSON.stringify(kind);
    const needed = [...reasons.keys()].find((step) => named.includes(step) || (kind.type === "hole" && step === body));
    const reason = off ? id : needed && reasons.get(needed);
    if (reason) reasons.set(id, reason);
    if (kind.type === "extrude") body = id;
  }
  return reasons;
}
