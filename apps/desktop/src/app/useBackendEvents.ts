import { useEffect } from "react";

import { backend } from "../shared/ipc/backend";
import { handleSessionEvent } from "../shared/state/session";
import { askBeforeClosing, syncProject } from "./projects";
import { takeRouterNews } from "./routerNews";
import { attempt, closeQuestionOf, shell } from "./shell";

/** Connects the window to the app: first its current state, then everything that happens. */
export function useBackendEvents(): void {
  useEffect(() => {
    const listeners = [
      backend.on.session((event) => void attempt(() => handleSessionEvent(event))),
      backend.on.routing(takeRouterNews),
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
