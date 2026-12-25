import { useEffect, useState } from "react";

import type { SceneRequest } from "../contract";
import { type Failure, toFailure } from "../ipc/failure";
import type { ProjectItem } from "../model/projectItems";
import { onItemChanged, useSession } from "../state/session";
import type { FlatController } from "./FlatController";

/** Whatever alters the look of a page reports its circuit, and whatever alters that of a board the board. */
const documentOf = (request: SceneRequest): ProjectItem =>
  request.type === "page" ? { type: "circuit", id: request.circuit } : { type: "board", id: request.board };

/** Shows a page or board and follows its changes. Tells why it failed, and the last good picture stays. */
export function useFlatScene(controller: FlatController | undefined, request: SceneRequest): Failure | null {
  const [failure, setFailure] = useState<Failure | null>(null);
  const epoch = useSession(({ epoch }) => epoch);

  useEffect(() => {
    if (!controller) return;
    let isCurrent = true;
    const show = async () => {
      try {
        const isShown = await controller.show(request);
        if (isCurrent && isShown) setFailure(null);
      } catch (cause) {
        if (isCurrent) setFailure(toFailure(cause));
      }
    };
    void show();
    const stop = onItemChanged(documentOf(request), () => void show());
    return () => {
      isCurrent = false;
      stop();
    };
  }, [controller, request, epoch]);

  return failure;
}
