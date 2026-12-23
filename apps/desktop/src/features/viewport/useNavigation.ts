import { type KeyboardEvent, type PointerEvent, type RefObject, useEffect, useRef } from "react";

import type { StandardView } from "./renderer/types";
import type { ViewportController } from "./ViewportController";

const CLICK_TOLERANCE = 4;
const WHEEL_ZOOM = 0.0015;
const KEY_ORBIT = 24;

export const VIEW_KEYS: Record<string, StandardView> = {
  1: "front",
  2: "back",
  3: "left",
  4: "right",
  5: "top",
  6: "bottom",
  7: "isometric",
};

interface Drag {
  pointer: number;
  mode: "orbit" | "pan";
  start: [number, number];
  last: [number, number];
  moved: boolean;
}

interface Handlers {
  hoverAt(x: number, y: number): void;
  clearHover(): void;
  clickAt(x: number, y: number, extend: boolean): void;
}

/** Left or middle drag orbits, right drag or Shift pans, the wheel zooms at the pointer. */
export function useNavigation(
  pane: RefObject<HTMLElement | null>,
  controller: ViewportController | undefined,
  { hoverAt, clearHover, clickAt }: Handlers,
) {
  const drag = useRef<Drag>(undefined);

  useEffect(() => {
    const element = pane.current;
    if (!element || !controller) return;
    const zoom = (event: WheelEvent) => {
      event.preventDefault();
      const [x, y] = position(element, event);
      controller.zoom(Math.exp(-event.deltaY * WHEEL_ZOOM), x, y);
    };
    // React registers wheel listeners as passive, which cannot stop the page from scrolling.
    element.addEventListener("wheel", zoom, { passive: false });
    return () => element.removeEventListener("wheel", zoom);
  }, [pane, controller]);

  return {
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (!controller || drag.current) return;
      const at = position(event.currentTarget, event);
      event.currentTarget.setPointerCapture(event.pointerId);
      drag.current = {
        pointer: event.pointerId,
        mode: event.button === 2 || event.shiftKey ? "pan" : "orbit",
        start: at,
        last: at,
        moved: false,
      };
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      const [x, y] = position(event.currentTarget, event);
      const active = drag.current;
      if (!active) return hoverAt(x, y);
      if (active.pointer !== event.pointerId) return;
      active.moved ||= Math.hypot(x - active.start[0], y - active.start[1]) > CLICK_TOLERANCE;
      if (!active.moved) return;
      clearHover();
      controller?.[active.mode](x - active.last[0], y - active.last[1]);
      active.last = [x, y];
    },
    onPointerUp: (event: PointerEvent<HTMLElement>) => {
      const active = drag.current;
      if (active?.pointer !== event.pointerId) return;
      drag.current = undefined;
      if (!active.moved && event.button === 0) {
        clickAt(...active.start, event.ctrlKey || event.shiftKey || event.metaKey);
      }
    },
    onPointerCancel: () => {
      drag.current = undefined;
    },
    onPointerLeave: clearHover,
    onContextMenu: (event: { preventDefault(): void }) => event.preventDefault(),
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      if (!controller || event.ctrlKey || event.altKey || event.metaKey || event.target !== event.currentTarget) return;
      if (!handleKey(controller, event.key, event.shiftKey)) return;
      event.preventDefault();
      event.stopPropagation();
    },
  };
}

function handleKey(controller: ViewportController, key: string, pan: boolean): boolean {
  const view = VIEW_KEYS[key];
  const direction = ARROWS[key];
  if (view) controller.setStandardView(view);
  else if (direction) controller[pan ? "pan" : "orbit"](direction[0] * KEY_ORBIT, direction[1] * KEY_ORBIT);
  else if (key === "+" || key === "=") controller.zoom(1.2);
  else if (key === "-") controller.zoom(1 / 1.2);
  else if (key.toLowerCase() === "f") controller.fit();
  else return false;
  return true;
}

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

function position(element: HTMLElement, event: { clientX: number; clientY: number }): [number, number] {
  const box = element.getBoundingClientRect();
  return [event.clientX - box.left, event.clientY - box.top];
}
