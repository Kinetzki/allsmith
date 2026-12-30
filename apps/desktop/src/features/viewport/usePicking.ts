import { useCallback, useEffect, useState } from "react";

import { memberId } from "../../shared/model/members";
import type { Pick } from "../../shared/renderer/types";
import { useIsActivePane } from "../../shared/state/pane";
import { clickShape, keepStanding, relocateShapes, selectComponent, useSelection } from "../../shared/state/selection";
import { useStore } from "../../shared/state/store";
import { topology } from "../../shared/state/topology";
import type { DocumentRef } from "../../shared/state/workspace";
import { bodiesOf, describePick, findTargets, isStillThere, reachOf, relocate, toPick } from "./pickedShapes";
import { isOnBoard } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

const isSamePick = (a: Pick | undefined, b: Pick | undefined) =>
  a?.body === b?.body && a?.kind === b?.kind && a?.index === b?.index;

interface PickingProps {
  controller: ViewportController | undefined;
  /** Nothing for what can only be looked at. */
  document: DocumentRef | null;
  /** Rises whenever the picture, or what is known about it, may have changed. */
  updates: number;
  /** Something is drawn over the model, so only a form that asks for shapes reaches it. */
  isCovered: boolean;
}

/** Turns pointer positions into selected faces, edges and components on boards, and highlights them. */
export function usePicking({ controller, document, updates, isCovered }: PickingProps) {
  const isActivePane = useIsActivePane();
  const [hover, setHover] = useState<Pick>();
  const shapes = useSelection((state) => state.shapes);
  const component = useSelection((state) => state.component);
  const pair = useSelection((state) => state.pair);
  const request = useSelection((state) => state.request);
  const topologies = useStore(topology, (state) => state.known);
  const accepts = request?.accepts;
  const isActive = document !== null && (!isCovered || request !== null);
  const chosen = request?.chosen;

  useEffect(() => {
    if (!document || !isActivePane) return;
    relocateShapes((shape) => relocate(shape, document));
    keepStanding((thing) => isStillThere(thing, document));
  }, [document, topologies, updates, isActivePane]);

  useEffect(() => {
    if (!controller || !document) return;
    // Until picture and topology match again, the old highlight is still right for the old picture.
    const members = chosen ? Object.keys(topologies) : shapes.map(({ member }) => memberId(member));
    if (!members.every((member) => controller.matches(topologies[member]?.revision))) return;
    const things = pair.length === 0 && component ? [component] : pair;
    const selected = [...things.flatMap((thing) => bodiesOf(thing, controller)), ...shapes.map(toPick)];
    controller.highlight(hover && reachOf(hover), chosen ? findTargets(chosen, document) : selected);
  }, [controller, document, hover, shapes, component, pair, chosen, topologies, updates]);

  const pickAt = useCallback(
    (x: number, y: number) => {
      const pick = isActive ? controller?.pick(x, y) : undefined;
      const isOffered = pick && (!accepts || (accepts.includes(pick.kind) && !isOnBoard(pick.body)));
      return isOffered ? pick : undefined;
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
      const picked = pick && describePick(pick, document, controller);
      if (pick && !picked) return;
      if (picked && "item" in picked) selectComponent(picked);
      else clickShape(picked ?? null, extend);
    },
  };
}
