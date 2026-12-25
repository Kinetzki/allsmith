import { useEffect, useMemo, useRef, useState } from "react";

import type { SceneRequest } from "../contract";
import type { Vec2 } from "../geometry/vector";
import type { Pointing } from "../renderer/useCanvasNavigation";
import { clickItem, keepItems, useItemSelection } from "../state/itemSelection";
import { isChanging } from "../state/session";
import { useShortcuts } from "../ui";
import type { FlatController } from "./FlatController";
import type { Answer, FlatTool, Spot } from "./tool";

/** For what can only be looked at. */
export const LOOKING: FlatTool = {
  look: (pointer) => ({ hovered: pointer?.item }),
  click: ({ item }, extend) => clickItem(item, extend),
};

/** What the tools have to know of the page or board that the picture shows. */
export interface Shown {
  /** Whether the project has what the picture calls by this name. The picture can be a moment older. */
  has(item: string): boolean;
  /** What a place belongs to where nothing is drawn, such as the inside of a footprint. */
  around?: ((at: Vec2) => string | undefined) | undefined;
  /** These items and those that are marked with them, because the picture has other names for their parts. */
  withParts?: ((items: string[]) => string[]) | undefined;
}

interface ToolProps extends Shown {
  request: SceneRequest;
  tool: FlatTool;
}

interface ToolHandlers extends Pointing {
  /** What the tool says about the place under the pointer. */
  hint: string | undefined;
  onKey(key: string, isRepeat: boolean): boolean;
  isTaken(key: string): boolean;
  onDoubleClick(): void;
}

/** Hands pointer and keys to the open tool, and shows what it wants to show. */
export function useFlatTool(controller: FlatController | undefined, { request, has, around, withParts, tool }: ToolProps): ToolHandlers {
  const [hovered, setHovered] = useState<string>();
  const [hint, setHint] = useState<string>();
  const selected = useItemSelection((state) => state.selected);
  const marked = useMemo(() => withParts?.(selected) ?? selected, [withParts, selected]);
  /** Also after it has left the picture, so that what follows the pointer waits at the edge. */
  const pointer = useRef<Vec2>(undefined);
  const isOver = useRef(false);
  const hasShift = useRef(false);

  const spotAt = (pixel: Vec2 | undefined): Spot | undefined => {
    if (!controller || !pixel) return undefined;
    const at = controller.position(...pixel);
    if (!at) return undefined;
    const drawn = controller.pick(...pixel);
    const item = drawn !== undefined && has(drawn) ? drawn : around?.(at);
    return { at, item, perPixel: controller.perPixel(), isStraight: hasShift.current };
  };

  const show = () => {
    const spot = spotAt(pointer.current);
    if (spot) tool.follow?.(spot);
    const look = tool.look(spot);
    setHovered(isOver.current ? look.hovered : undefined);
    setHint(look.hint);
    controller?.overlay.show(look);
  };

  /** What was shown at that moment stays until the picture has what was done. Says whether anything was done. */
  const act = (run: (spot: Spot | undefined) => Answer | false | void, pixel = pointer.current): boolean => {
    const spot = spotAt(pixel);
    const look = tool.look(spot);
    const answer = run(spot);
    if (answer) controller?.overlay.keep(look, answer);
    return answer !== false;
  };
  const actAt = (run: ((spot: Spot) => Answer | void) | undefined, pixel?: Vec2) =>
    act((spot) => spot && run?.(spot), pixel);

  const latest = useRef(show);
  useEffect(() => {
    latest.current = show;
    show();
  }, [controller, request, has, tool]);
  useEffect(() => controller?.onCamera(() => latest.current()), [controller]);

  useEffect(() => keepItems(has), [has]);
  // Also with a new request, because opening another page forgets the highlight.
  useEffect(() => controller?.highlight(hovered, marked), [controller, hovered, marked, request]);

  useShortcuts(
    Object.fromEntries(Object.entries(tool.keys ?? {}).map(([key, run]) => [key, () => act(run)])),
  );

  const setOver = (isNow: boolean) => {
    isOver.current = isNow;
    show();
  };

  const { press } = tool;
  return {
    hint,
    pointerAt: (x, y, isHeld) => {
      pointer.current = [x, y];
      hasShift.current = isHeld;
    },
    hoverAt: () => setOver(true),
    clearHover: () => setOver(false),
    pressAt: press && ((x, y, count) => actAt((spot) => press(spot, count > 1), [x, y])),
    // The tool can have changed since the button went down.
    clickAt: (x, y, extend) => actAt((spot) => (press ? press(spot, false) : tool.click?.(spot, extend)), [x, y]),
    dragging: {
      begin: (x, y) => actAt(tool.grab, [x, y]),
      follow: show,
      end: () => actAt(tool.drop),
      cancel: () => tool.cancel?.(),
    },
    onKey: (key, isRepeat) => {
      const direction = STEPS[key];
      if (!direction || !tool.nudge) return false;
      // A key that is held down must not ask for changes faster than the app can make them.
      if (!isRepeat || !isChanging()) tool.nudge(direction);
      return true;
    },
    isTaken: (key) => tool.keys?.[key.length === 1 ? key.toLowerCase() : key] !== undefined,
    onDoubleClick: () => tool.open?.(),
  };
}

/** One step for each arrow. On a page, y points up. */
const STEPS: Record<string, Vec2> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, 1],
  ArrowDown: [0, -1],
};
