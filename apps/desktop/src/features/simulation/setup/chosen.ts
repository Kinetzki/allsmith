import type { Circuit, CircuitId, SavedSetup, TestSetupId } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";

const chosen = createDocumentMemory<TestSetupId>();

/** The test setup that was chosen last, or the first one when that is gone. */
export function useChosenSetup({ id, test_setups }: Circuit): SavedSetup | undefined {
  const last = chosen.useValue(id);
  return test_setups.find((setup) => setup.id === last) ?? test_setups[0];
}

export const chooseSetup = (circuit: CircuitId, setup: TestSetupId) => chosen.set(circuit, setup);

const formOpen = createDocumentMemory<boolean>();

/** Whether what stands in the test setup is shown beside what came out. */
export const useIsFormOpen = (circuit: CircuitId): boolean => formOpen.useValue(circuit) ?? false;
export const showForm = (circuit: CircuitId, isOpen: boolean) => formOpen.set(circuit, isOpen);
