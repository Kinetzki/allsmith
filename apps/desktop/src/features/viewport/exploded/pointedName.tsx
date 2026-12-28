import { useEffect, useState } from "react";

import type { Project } from "../../../shared/contract";
import type { Camera } from "../../../shared/geometry/camera";
import { componentIn, nameOnBoard } from "../../../shared/model/boardComponents";
import { assemblyOf, instanceName } from "../../../shared/model/lookup";
import type { Pointing } from "../../../shared/renderer/useCanvasNavigation";
import { session } from "../../../shared/state/session";
import type { DocumentRef } from "../../../shared/state/workspace";
import { resolveSceneBody } from "../scene/sceneBody";
import type { ViewportController } from "../ViewportController";

interface Pointed {
  name: string;
  x: number;
  y: number;
}

/** As the list of the assembly calls it. A component of a board has the name of the board with it. */
function nameOf(body: string, project: Project, document: DocumentRef): string | undefined {
  const assembly = assemblyOf(project, document);
  const owner = resolveSceneBody(body, project, document);
  if (!assembly || !owner?.instance) return undefined;
  const place = instanceName(project, assembly, owner.instance);
  if (!("item" in owner)) return place;
  const found = componentIn(project, assembly, owner);
  return found && `${nameOnBoard(found.component)} on ${place}`;
}

/**
 * Tells what the pointer is on, as long as there is a `document`. The name goes when the picture changes under the
 * pointer, and comes back when that moves.
 */
export function usePointedName(controller: ViewportController | undefined, document: DocumentRef | null) {
  const [pointed, setPointed] = useState<Pointed>();

  useEffect(() => {
    if (!controller || !document) return;
    const forget = () => setPointed(undefined);
    const stop = controller.onCamera(forget);
    return () => {
      stop();
      forget();
    };
  }, [controller, document]);

  return {
    pointed,
    /** The same with the name. */
    naming: ({ hoverAt, clearHover, ...rest }: Pointing): Pointing => ({
      ...rest,
      hoverAt: (x, y) => {
        hoverAt(x, y);
        const { snapshot } = session.get();
        const body = document && controller?.pick(x, y)?.body;
        const name = body && snapshot ? nameOf(body, snapshot.project, document) : undefined;
        setPointed(name === undefined ? undefined : { name, x, y });
      },
      clearHover: () => {
        clearHover();
        setPointed(undefined);
      },
    }),
  };
}

/** Stands on the side of the pointer where there is more room, so that it stays in the picture. */
export function PointedName({ pointed: { name, x, y }, camera: { width, height } }: { pointed: Pointed; camera: Camera }) {
  const sideways = x < width / 2 ? { left: x + 14 } : { right: width - x + 8 };
  const upright = y < height / 2 ? { top: y + 14 } : { bottom: height - y + 8 };
  return (
    <p className="vp-pointed" style={{ ...sideways, ...upright }}>
      {name}
    </p>
  );
}
