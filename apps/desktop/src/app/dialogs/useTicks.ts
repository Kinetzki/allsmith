import { useState } from "react";

import { useAction } from "../../shared/ui";
import { closeQuestion, type Question, shell } from "../shell";

/** Ticks that differ from what the project says, until `goOn` has the project keep them. */
export function useTicks(question: Question) {
  const [ticks, setTicks] = useState<ReadonlyMap<string, boolean>>(new Map());
  const { busy, failure, run } = useAction();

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

  const goOn = (keep: (ticks: ReadonlyMap<string, boolean>) => Promise<void>, next: () => Promise<void>) =>
    void run(async () => {
      await keep(ticks);
      // An agent's script can hold the change up for so long that the user has given up meanwhile.
      if (shell.get().question !== question) return;
      closeQuestion();
      void next();
    });

  return { ticks, tick, goOn, busy, failure };
}
