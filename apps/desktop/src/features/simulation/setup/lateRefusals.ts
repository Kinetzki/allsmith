import type { Circuit, CircuitId, TestSetupId } from "../../../shared/contract";
import { createProjectMemory } from "../../../shared/state/projectMemory";

interface LateRefusal {
  setup: TestSetupId;
  reason: string;
}

const kept = createProjectMemory<LateRefusal>();

export const keepRefusal = (circuit: CircuitId, refusal: LateRefusal) => kept.set(circuit, refusal);
export const forgetRefusal = (circuit: CircuitId) => kept.forget(circuit);

/**
 * Why an entry was refused whose field was gone by then, until something else is entered. Names the test setup if it is
 * not the one that is shown.
 */
export function useKeptRefusal({ id, test_setups }: Circuit, shown: TestSetupId | undefined): string | undefined {
  const refusal = kept.useValue(id);
  if (!refusal || refusal.setup === shown) return refusal?.reason;
  const setup = test_setups.find((one) => one.id === refusal.setup);
  return setup && `${setup.name}, ${refusal.reason}`;
}
