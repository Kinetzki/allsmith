import type { RefObject } from "react";

import { type Pointing, useCanvasNavigation } from "../renderer/useCanvasNavigation";
import type { FlatController } from "./FlatController";

interface FlatPointing extends Pointing {
  onKey?(key: string, isRepeat: boolean): boolean;
  isTaken?(key: string): boolean;
}

/** Right or middle drag pans, and so does Shift. A plain left drag belongs to the open tool. */
export const useFlatNavigation = (
  pane: RefObject<HTMLElement | null>,
  controller: FlatController | undefined,
  pointing: FlatPointing,
) =>
  useCanvasNavigation<"pan">(pane, controller, pointing, {
    dragOf: ({ button, shiftKey }) => (button === 0 && !shiftKey ? undefined : "pan"),
    arrowsOf: () => "pan",
    onKey: pointing.onKey,
    isTaken: pointing.isTaken,
  });
