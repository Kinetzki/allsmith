import { useCallback, useEffect, useState } from "react";

import { clickShape, relocateShapes, useSelection } from "../../shared/state/selection";
import { useStore } from "../../shared/state/store";
import { topology } from "../../shared/state/topology";
import type { DocumentRef } from "../../shared/state/workspace";
import { describePick, findTargets, relocate, toPick } from "./pickedShapes";
import type { Pick } from "./renderer/types";
import type { ViewportController } from "./ViewportController";

const isSamePick = (a: Pick | undefined, b: Pick | undefined) =>
  a?.body === b?.body && a?.kind === b?.kind && a?.index === b?.index;

interface PickingProps {
  controller: ViewportController | undefined;
  document: DocumentRef | null;
  /** Rises whenever the picture, or what is known about it, may have changed. */
  updates: number;
  /** Something is drawn over the model, so only a form that asks for shapes reaches it. */
  isCovered: boolean;
}

/** Turns pointer positions into selected faces and edges, and highlights them. */
export function usePicking({ controller, document, updates, isCovered }: PickingProps) {
  const [hover, setHover] = useState<Pick>();
  const shapes = useSelection((state) => state.shapes);
  const request = useSelection((state) => state.request);
  const topologies = useStore(topology, (state) => state.parts);
  const accepts = request?.accepts;
  const isActive = !isCovered || request !== null;
  const chosen = request?.chosen;

  useEffect(() => {
    if (document) relocateShapes((shape) => relocate(shape, document));
  }, [document, topologies, updates]);

  useEffect(() => {
    if (!controller || !document) return;
    // Until picture and topology match again, the old highlight is still right for the old picture.
    const parts = chosen ? Object.keys(topologies) : shapes.map(({ part }) => part);
    if (!parts.every((part) => controller.matches(topologies[part]?.revision))) return;
    controller.highlight(hover, chosen ? findTargets(chosen, document) : shapes.map(toPick));
  }, [controller, document, hover, shapes, chosen, topologies, updates]);

  const pickAt = useCallback(
    (x: number, y: number) => {
      const pick = isActive ? controller?.pick(x, y) : undefined;
      return pick && (!accepts || accepts.includes(pick.kind)) ? pick : undefined;
    },
    [controller, accepts, isActive],
  );

  return {
    hoverAt: (x: number, y: number) => {
      const next = pickAt(x, y);
      if (!isSamePick(next, hover)) setHover(next);
    },
    clearHover: () => setHover(undefined),
    clickAt: (x: number, y: number, extend: boolean) => {
      if (!controller || !document || !isActive) return;
      const pick = pickAt(x, y);
      const shape = pick && describePick(pick, document, controller);
      if (pick && !shape) return;
      clickShape(shape ?? null, extend);
    },
  };
}
