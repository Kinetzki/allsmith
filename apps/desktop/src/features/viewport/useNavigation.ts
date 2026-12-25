import type { RefObject } from "react";

import type { StandardView } from "../../shared/renderer/types";
import { type Pointing, useCanvasNavigation } from "../../shared/renderer/useCanvasNavigation";
import type { ViewportController } from "./ViewportController";

export const VIEW_KEYS: Record<string, StandardView> = {
  1: "front",
  2: "back",
  3: "left",
  4: "right",
  5: "top",
  6: "bottom",
  7: "isometric",
};

/** Left or middle drag orbits, right drag or Shift pans. */
export const useNavigation = (
  pane: RefObject<HTMLElement | null>,
  controller: ViewportController | undefined,
  picking: Pointing,
) =>
  useCanvasNavigation<"pan" | "orbit">(pane, controller, picking, {
    dragOf: ({ button, shiftKey }) => (button === 2 || shiftKey ? "pan" : "orbit"),
    arrowsOf: (shiftKey) => (shiftKey ? "pan" : "orbit"),
    onKey: (key) => {
      const view = VIEW_KEYS[key];
      if (view) controller?.setStandardView(view);
      return view !== undefined;
    },
  });
