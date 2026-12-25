import { useEffect, useState } from "react";

import { type Failure, toFailure } from "../ipc/failure";

/** What the app said to a question: one of both. */
export interface Reply<T> {
  question: string;
  value?: T;
  failure?: Failure;
}

/**
 * Asks the app whenever the question is another one. Only the reply to the latest counts. Until it is there, the
 * previous reply stays, which its `question` tells.
 */
export function useReply<T>(
  question: string | undefined,
  ask: (question: string) => Promise<T>,
): Reply<T> | undefined {
  const [reply, setReply] = useState<Reply<T>>();
  useEffect(() => {
    if (question === undefined) return;
    let isWanted = true;
    ask(question).then(
      (value) => isWanted && setReply({ question, value }),
      (cause: unknown) => isWanted && setReply({ question, failure: toFailure(cause) }),
    );
    return () => {
      isWanted = false;
    };
  }, [question]);
  return reply;
}
