/**
 * Lets `work` run only once at a time. Calls that come while it runs share one more run, because what it
 * brings may be older than the reason for the call.
 */
export function oneAtATime(work: () => Promise<void>): () => Promise<void> {
  let running: Promise<void> | null = null;
  let isWantedAgain = false;
  return () => {
    if (running) {
      isWantedAgain = true;
      return running;
    }
    running = (async () => {
      try {
        do {
          isWantedAgain = false;
          await work();
        } while (isWantedAgain);
      } finally {
        running = null;
      }
    })();
    return running;
  };
}
