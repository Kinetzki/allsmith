import { useEffect, useRef, useState } from "react";

import { type Failure, toFailure } from "../ipc/failure";
import { oneAtATime } from "./oneAtATime";

/** What the app said to a question: one of both. */
export interface Reply<T, Q = string> {
  question: Q;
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

/**
 * Like `useReply`, for questions that come faster than the app can answer, such as while the user zooms. Only one is
 * asked at a time, and of those that come up meanwhile only the latest. A question is data and nothing else.
 */
export function useReplyInTurn<T, Q>(
  question: Q | undefined,
  ask: (question: Q) => Promise<T>,
): Reply<T, Q> | undefined {
  const [reply, setReply] = useState<Reply<T, Q>>();
  const latest = useRef({ question, ask });
  useEffect(() => {
    latest.current = { question, ask };
  });
  const [askLatest] = useState(() =>
    oneAtATime(async () => {
      const { question, ask } = latest.current;
      if (question === undefined) return;
      try {
        setReply({ question, value: await ask(question) });
      } catch (cause) {
        setReply({ question, failure: toFailure(cause) });
      }
    }),
  );
  useEffect(() => void askLatest(), [JSON.stringify(question)]);
  return reply;
}
