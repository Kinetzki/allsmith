import { useEffect, useRef, useState } from "react";

import type { Member, Project, ShownModel } from "../../shared/contract";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { assemblyOf } from "../../shared/model/lookup";
import { memberId } from "../../shared/model/members";
import { oneAtATime } from "../../shared/state/oneAtATime";
import { onChanged, onShapesLoaded, session, useSession } from "../../shared/state/session";
import { loadTopology } from "../../shared/state/topology";
import { shownMembers } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

/** Whether a model looks different when one of these has changed: itself, or a part or board that stands in it. */
function isMadeOf(ids: string[], model: ShownModel, project: Project | undefined): boolean {
  const members = assemblyOf(project, model)?.instances.map(memberId) ?? [];
  return [model.id, ...members].some((id) => ids.includes(id));
}

interface SceneState {
  failure: Failure | null;
  isEmpty: boolean;
  /** Why a board by itself has no body, if it has none. */
  withoutBody: string | null;
  /**
   * Rises with every picture, because the renderer drops highlights on replaced bodies, and with every
   * change to something else, because the picture may already have waited for that news.
   */
  updates: number;
}

interface SceneOptions {
  /** How far apart the parts of the model are shown, or nothing while it is put together. */
  exploded?: number | undefined;
  /** Whether its faces and edges can be selected. Only then are they read. */
  canSelect?: boolean;
}

/** Shows a model and follows its changes. After a failure the last good picture stays. */
export function useScene(
  controller: ViewportController | undefined,
  model: ShownModel | null,
  { exploded, canSelect = true }: SceneOptions = {},
): SceneState {
  const [state, setState] = useState<SceneState>({ failure: null, isEmpty: false, withoutBody: null, updates: 0 });
  const epoch = useSession(({ epoch }) => epoch);
  const askAgain = useRef<() => void>(undefined);
  const type = model?.type;
  const id = model?.id;

  // Comes before the effect that asks for the model, because the question depends on it.
  useEffect(() => {
    if (controller?.explode(exploded)) askAgain.current?.();
  }, [controller, exploded]);

  useEffect(() => {
    if (!controller || !type || !id) return;
    const shown: ShownModel = { type, id };
    let isCurrent = true;
    const run = async (work: () => Promise<void>) => {
      try {
        await work();
      } catch (cause) {
        const failure = toFailure(cause);
        if (isCurrent) setState((previous) => ({ ...previous, failure }));
      }
    };
    // While the shapes of a board are being loaded, there is news every few moments.
    const showScene = oneAtATime(() =>
      run(async () => {
        if (!isCurrent) return;
        const { bodyCount, withoutBody } = await controller.show(shown);
        if (!isCurrent) return;
        setState(({ updates }) => ({ failure: null, isEmpty: bodyCount === 0, withoutBody, updates: updates + 1 }));
      }),
    );
    const loadTopologies = (members: Member[]) =>
      run(async () => {
        if (canSelect) await Promise.all(members.map(loadTopology));
      });

    askAgain.current = () => void showScene();

    const { snapshot } = session.get();
    let noted = snapshot?.revision;
    if (snapshot) controller.noteChange(snapshot.revision, true);
    void showScene();
    if (snapshot) void loadTopologies(shownMembers(snapshot, shown));

    const stopChanges = onChanged((changed, revision) => {
      const { snapshot } = session.get();
      const ids = changed.flatMap((item) => ("id" in item ? [item.id] : []));
      const isAffected = isMadeOf(ids, shown, snapshot?.project);
      // A board is named once more when its copper areas have caught up, which can overlap with the next change. That
      // changes how it looks, but not its faces.
      if (noted !== undefined && revision <= noted) {
        if (isAffected) void showScene();
        return;
      }
      noted = revision;
      controller.noteChange(revision, isAffected);
      if (!snapshot || !isAffected) {
        setState((previous) => ({ ...previous, updates: previous.updates + 1 }));
        return;
      }
      void showScene();
      const isTouched = (member: Member) => ids.includes(shown.id) || ids.includes(memberId(member));
      void loadTopologies(shownMembers(snapshot, shown).filter(isTouched));
    });
    const stopShapes = onShapesLoaded((boards) => {
      if (isMadeOf(boards, shown, session.get().snapshot?.project)) void showScene();
    });
    return () => {
      isCurrent = false;
      stopChanges();
      stopShapes();
    };
  }, [controller, type, id, epoch, canSelect]);

  return state;
}
