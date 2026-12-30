import { type Failure, fieldReason, toFailure } from "../ipc/failure";
import { useIsThere } from "../state/useIsThere";
import { useAction } from "../ui";

interface ShapeAction {
  busy: boolean;
  /** Why the latest one was refused. */
  reason: string | undefined;
  run(work: () => Promise<unknown>): void;
}

/** What a button does with a 3D shape. `onLost` hears of a refusal when the button is gone by then. */
export function useShapeAction(onLost: (failure: Failure) => void): ShapeAction {
  const isThere = useIsThere();
  const { busy, failure, run } = useAction();
  const start = (work: () => Promise<unknown>) =>
    run(async () => {
      try {
        await work();
      } catch (cause) {
        const refusal = toFailure(cause);
        // Nobody misses it once the project is closed.
        if (!isThere() && refusal.code !== "CANCELLED") onLost(refusal);
        throw refusal;
      }
    });
  return { busy, reason: failure ? fieldReason(failure) : undefined, run: (work) => void start(work) };
}
