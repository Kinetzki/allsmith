import { useEffect } from "react";

import type { ShownModel } from "../../shared/contract";
import { bodiesOfInstance, bodiesOfStep, useHiding } from "../../shared/state/hiding";
import { clearItems, useItemSelection } from "../../shared/state/itemSelection";
import { useIsActivePane } from "../../shared/state/pane";
import { clearSelection, useSelection } from "../../shared/state/selection";
import { useTask } from "../../shared/state/workspace";
import { useShortcuts } from "../../shared/ui";
import { startOfBodies } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

export interface HiddenBodies {
  /** How many things are missing in the picture because they are hidden. */
  count: number;
  /** Whether anything is selected that can be hidden. */
  hasSelection: boolean;
  hideSelection(): void;
  showOnlySelection(): void;
  showEverything(): void;
}

/** What the names of the selected bodies start with. In an assembly, a part or board is meant as a whole. */
function useSelectedStarts(model: ShownModel | null): string[] {
  const items = useItemSelection(({ selected }) => selected);
  const { shapes, component, pair, feature } = useSelection((state) => state);
  const task = useTask();
  if (model?.type === "board") return items.map((item) => `${item}:`);
  if (pair.length > 0) return pair.map(startOfBodies);
  if (component) return [startOfBodies(component)];
  if (shapes.length > 0) {
    return shapes.map(({ instance, body }) => (instance ? bodiesOfInstance(instance) : bodiesOfStep(body.feature)));
  }
  if (task.type === "place_instance") return [bodiesOfInstance(task.instance)];
  return feature ? [bodiesOfStep(feature)] : [];
}

/** Names all of these bodies but the kept ones, and an instance as a whole wherever nothing of it is kept. */
function startsBesides(bodies: string[], kept: string[]): string[] {
  const others = bodies.filter((body) => !kept.some((start) => body.startsWith(start)));
  const starts = others.map((body) => {
    const instance = body.slice(0, body.indexOf("/") + 1);
    const isWhole = instance !== "" && !kept.some((start) => start.startsWith(instance));
    return isWhole ? instance : body.slice(0, body.lastIndexOf(":") + 1);
  });
  return [...new Set(starts)];
}

/** What a pane does not show of its model, with the keys that change it while the pane is the active one. */
export function useHiddenBodies(controller: ViewportController | undefined, model: ShownModel | null): HiddenBodies {
  const { hidden, hide, hideOnly } = useHiding(model?.id ?? "");
  const isActive = useIsActivePane();
  useEffect(() => controller?.hide(hidden), [controller, hidden]);
  const inPicture = (starts: readonly string[]) => starts.filter((start) => controller?.bodiesOf(start).length);
  const selected = inPicture([...new Set(useSelectedStarts(model))]);
  const view: HiddenBodies = {
    count: inPicture(hidden).length,
    hasSelection: selected.length > 0,
    hideSelection: () => {
      hide(selected);
      clearSelection();
      clearItems();
    },
    showOnlySelection: () => hideOnly(startsBesides(controller?.bodiesOf("") ?? [], selected)),
    showEverything: () => hideOnly([]),
  };
  useShortcuts({
    h: () => isActive && view.hasSelection && view.hideSelection(),
    i: () => isActive && view.hasSelection && view.showOnlySelection(),
    "shift+h": () => isActive && view.count > 0 && view.showEverything(),
  });
  return view;
}
