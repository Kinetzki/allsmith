import { useEffect, useState } from "react";

import type { ChangedItem, ModelRef, Project } from "../../shared/contract";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { onChanged, session, useSession } from "../../shared/state/session";
import { loadTopology } from "../../shared/state/topology";
import { shownParts } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

/** Whether a change can have altered what a model looks like. */
function affects(changed: ChangedItem[], model: ModelRef, project: Project): boolean {
  const parts = shownParts(project, model);
  return changed.some(
    (item) =>
      (item.type === model.type && item.id === model.id) || (item.type === "part" && parts.includes(item.id)),
  );
}

interface SceneState {
  failure: Failure | null;
  isEmpty: boolean;
  /**
   * Rises with every picture, because the renderer drops highlights on replaced bodies, and with every
   * change to something else, because the picture may already have waited for that news.
   */
  updates: number;
}

/** Shows a model and follows its changes. After a failure the last good picture stays. */
export function useScene(controller: ViewportController | undefined, model: ModelRef | null): SceneState {
  const [state, setState] = useState<SceneState>({ failure: null, isEmpty: false, updates: 0 });
  const epoch = useSession(({ epoch }) => epoch);
  const type = model?.type;
  const id = model?.id;

  useEffect(() => {
    if (!controller || !type || !id) return;
    const shown: ModelRef = { type, id };
    let isCurrent = true;
    const run = async (work: () => Promise<void>) => {
      try {
        await work();
      } catch (cause) {
        const failure = toFailure(cause);
        if (isCurrent) setState((previous) => ({ ...previous, failure }));
      }
    };
    const showScene = () =>
      run(async () => {
        const { bodyCount } = await controller.show(shown);
        if (isCurrent) setState(({ updates }) => ({ failure: null, isEmpty: bodyCount === 0, updates: updates + 1 }));
      });
    const loadParts = (parts: string[]) => run(async () => void (await Promise.all(parts.map(loadTopology))));

    const { snapshot } = session.get();
    if (snapshot) controller.noteChange(snapshot.revision, true);
    void showScene();
    if (snapshot) void loadParts(shownParts(snapshot.project, shown));

    const stop = onChanged((changed, revision) => {
      const project = session.get().snapshot?.project;
      const isAffected = project !== undefined && affects(changed, shown, project);
      controller.noteChange(revision, isAffected);
      if (!isAffected) {
        setState((previous) => ({ ...previous, updates: previous.updates + 1 }));
        return;
      }
      void showScene();
      const touched = new Set(changed.flatMap((item) => (item.type === "part" ? [item.id] : [])));
      const assemblyChanged = changed.some((item) => item.type === "assembly");
      void loadParts(shownParts(project, shown).filter((part) => assemblyChanged || touched.has(part)));
    });
    return () => {
      isCurrent = false;
      stop();
    };
  }, [controller, type, id, epoch]);

  return state;
}
