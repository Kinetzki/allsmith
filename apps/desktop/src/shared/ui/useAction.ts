import { useCallback, useState } from "react";

import { type Failure, toFailure } from "../ipc/failure";

interface Action {
  busy: boolean;
  failure: Failure | null;
  /** Resolves to whether it worked. A failure is kept for display beside the control. */
  run(work: () => Promise<unknown>): Promise<boolean>;
  clear(): void;
}

export function useAction(): Action {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const run = useCallback(async (work: () => Promise<unknown>) => {
    setBusy(true);
    setFailure(null);
    try {
      await work();
      return true;
    } catch (cause) {
      setFailure(toFailure(cause));
      return false;
    } finally {
      setBusy(false);
    }
  }, []);
  const clear = useCallback(() => setFailure(null), []);
  return { busy, failure, run, clear };
}
