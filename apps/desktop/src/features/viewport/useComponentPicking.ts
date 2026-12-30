import { useEffect, useState } from "react";

import type { BoardId } from "../../shared/contract";
import { componentOn } from "../../shared/model/boardComponents";
import type { Highlight } from "../../shared/renderer/types";
import type { Pointing } from "../../shared/renderer/useCanvasNavigation";
import { clickItem, useItemSelection } from "../../shared/state/itemSelection";
import { session } from "../../shared/state/session";
import { componentOfBody } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

interface ComponentPickingProps {
  controller: ViewportController | undefined;
  /** Nothing while something else is shown. */
  board: BoardId | undefined;
  /** Rises with every picture, because the renderer drops highlights on replaced bodies. */
  updates: number;
}

const wholeBody = (body: string): Highlight => ({ body, kind: "body", index: 0 });

/** All bodies of these components of a board by itself. */
export const bodiesOfItems = (items: readonly string[], controller: ViewportController): Highlight[] =>
  items.flatMap((item) => controller.bodiesOf(`${item}:`)).map(wholeBody);

/**
 * On a board by itself, components are selected like in its flat picture, and with it. Everything else on the board can
 * be selected there only.
 */
export function useComponentPicking({ controller, board, updates }: ComponentPickingProps): Pointing {
  const [hovered, setHovered] = useState<string>();
  const selected = useItemSelection((state) => state.selected);

  useEffect(() => {
    if (!controller || !board) return;
    controller.highlight(hovered === undefined ? undefined : wholeBody(hovered), bodiesOfItems(selected, controller));
  }, [controller, board, hovered, selected, updates]);

  /** The body of a component there. The picture can be a moment older than the project. */
  const bodyAt = (x: number, y: number): string | undefined => {
    const body = controller?.pick(x, y)?.body;
    const item = body && componentOfBody(body);
    const project = session.get().snapshot?.project;
    const shown = project?.boards.find(({ id }) => id === board);
    return project && shown && item && componentOn(project, shown, item) ? body : undefined;
  };

  return {
    hoverAt: (x, y) => setHovered(bodyAt(x, y)),
    clearHover: () => setHovered(undefined),
    clickAt: (x, y, extend) => {
      const body = bodyAt(x, y);
      clickItem(body && componentOfBody(body), extend);
    },
  };
}
