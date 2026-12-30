import { useEffect, useRef, useState } from "react";

import { useAction } from "../../shared/ui";

/** Ticks that differ from what the project says, until `goOn` has the project keep them. */
export function useTicks() {
  const [ticks, setTicks] = useState<ReadonlyMap<string, boolean>>(new Map());
  const { busy, failure, run } = useAction();
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);

  /** `items` are ids, each with what the project says. */
  const tick = (items: [id: string, isTicked: boolean][], next: boolean) =>
    setTicks((before) => {
      const after = new Map(before);
      for (const [id, isTicked] of items) {
        if (isTicked === next) after.delete(id);
        else after.set(id, next);
      }
      return after;
    });

  const goOn = (keep: (ticks: ReadonlyMap<string, boolean>) => Promise<void>, next: () => void) =>
    void run(async () => {
      await keep(ticks);
      // An agent's script can hold the change up for so long that the user has given up meanwhile.
      if (isOpen.current) next();
    });

  return { ticks, tick, goOn, busy, failure };
}
