import type { DisplayUnits, ModelRef, Weight } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useSession } from "../../../shared/state/session";
import { useReply } from "../../../shared/state/useReply";
import type { Fact } from "../../../shared/ui";
import { formatPosition } from "../../../shared/units/length";
import { formatWeight } from "../../../shared/units/weight";

/** After a change, the last answer stays until the new one is there. */
export function useWeight(model: ModelRef) {
  const revision = useSession((state) => state.snapshot?.revision);
  return useReply(JSON.stringify([model, revision]), () => backend.query.weight(model));
}

/** Nothing as long as nothing is counted. */
export const weightFacts = (weight: Weight | undefined, units: DisplayUnits): Fact[] =>
  weight?.center
    ? [
        ["Weight", formatWeight(weight.grams, units)],
        ["Center of mass", formatPosition(weight.center, units)],
      ]
    : [];
