import { useEffect } from "react";

import { backend } from "../shared/ipc/backend";
import { handleSessionEvent, session } from "../shared/state/session";
import { hearOfSimulation } from "../shared/state/simulation";
import { answerAgent } from "./agentQuestions";
import { askBeforeClosing, followAgent, syncProject } from "./projects";
import { takeRouterNews } from "./routerNews";
import { attempt, closeQuestionOf, shell } from "./shell";

/** Connects the window to the app: first its current state, then everything that happens. */
export function useBackendEvents(): void {
  useEffect(() => {
    const listeners = [
      backend.on.session((event) =>
        void attempt(async () => {
          await handleSessionEvent(event);
          // An agent has given the answer.
          if (session.get().project?.recovery === "none") closeQuestionOf("recovery");
        }),
      ),
      backend.on.routing(takeRouterNews),
      backend.on.simulation(hearOfSimulation),
      backend.on.agentAsks((asked) => void attempt(() => answerAgent(asked))),
      backend.on.projectSwitched(followAgent),
      backend.on.closeRequested(askBeforeClosing),
      backend.on.closeCancelled(() => closeQuestionOf("unsaved")),
    ];
    void attempt(async () => {
      await Promise.all(listeners);
      shell.set({ settings: await backend.settings.get(), agents: await backend.agent.status() });
      await syncProject();
    });
    return () => {
      for (const listener of listeners) void listener.then((stop) => stop(), () => undefined);
    };
  }, []);
}
