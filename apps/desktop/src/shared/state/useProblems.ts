import { useEffect, useState } from "react";

import type { CheckedItem, Problems } from "../contract";
import { backend } from "../ipc/backend";
import { type Failure, toFailure } from "../ipc/failure";
import { oneAtATime } from "./oneAtATime";
import { onItemChanged, useSession } from "./session";

interface ProblemsState {
  /** Nothing until the app has answered for the first time. */
  found: Problems | null;
  /** Whether a check was finished since the list is there. Before that, an empty one means nothing. */
  wasChecked: boolean;
  /** Why `found` may be older than the project. */
  failure: Failure | null;
}

/** What is wrong with a circuit or board. As long as `isShown`, it is asked for again after every change. */
export function useProblems({ type, id }: CheckedItem, isShown: boolean): ProblemsState {
  const [state, setState] = useState<ProblemsState>({ found: null, wasChecked: false, failure: null });
  const epoch = useSession(({ epoch }) => epoch);

  useEffect(() => {
    if (!isShown) return;
    const item = { type, id };
    let isCurrent = true;
    const refresh = oneAtATime(async () => {
      try {
        const found = await backend.query.problems(item);
        if (!isCurrent) return;
        setState(({ wasChecked }) => ({ found, wasChecked: wasChecked || found.is_settled, failure: null }));
      } catch (cause) {
        if (isCurrent) setState((last) => ({ ...last, failure: toFailure(cause) }));
      }
    });
    void refresh();
    const stop = onItemChanged(item, () => void refresh());
    return () => {
      isCurrent = false;
      stop();
    };
  }, [type, id, isShown, epoch]);

  return state;
}
