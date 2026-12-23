import { type PointerEvent, type RefObject, useCallback, useEffect, useRef, useState } from "react";

import type { Vec2 } from "../../../shared/geometry/vector";

const MARGIN = 24;
const WHEEL_ZOOM = 0.0015;
const CLOSEST = 0.005;
const FURTHEST = 5;

/** The part of the paper in the window: its top left corner and the millimetres per pixel. */
export interface SheetView {
  left: number;
  top: number;
  perPixel: number;
}

export interface Paper {
  width: number;
  height: number;
}

function fitted({ width, height }: Paper, [paneWidth, paneHeight]: Vec2): SheetView {
  const room = (size: number) => Math.max(1, size - 2 * MARGIN);
  const perPixel = Math.max(width / room(paneWidth), height / room(paneHeight));
  return { left: (width - paneWidth * perPixel) / 2, top: (height + paneHeight * perPixel) / 2, perPixel };
}

/** The paper point below the pointer stays where it is. */
function zoomedAt(view: SheetView, factor: number, [x, y]: Vec2): SheetView {
  const perPixel = Math.min(FURTHEST, Math.max(CLOSEST, view.perPixel / factor));
  const shift = view.perPixel - perPixel;
  return { left: view.left + x * shift, top: view.top - y * shift, perPixel };
}

export const toPaper = ({ left, top, perPixel }: SheetView, [x, y]: Vec2): Vec2 => [
  left + x * perPixel,
  top - y * perPixel,
];

/** Zooms with the wheel and pans with the middle or right button. */
export function useSheetView(pane: RefObject<HTMLElement | null>, { width, height }: Paper) {
  const [size, setSize] = useState<Vec2>([0, 0]);
  /** Missing while the whole sheet is kept in view. */
  const [chosen, setChosen] = useState<SheetView>();
  const drag = useRef<Vec2>(undefined);
  const view = chosen ?? fitted({ width, height }, size);
  const latest = useRef(view);
  useEffect(() => {
    latest.current = view;
  });

  useEffect(() => setChosen(undefined), [width, height]);

  useEffect(() => {
    const element = pane.current;
    if (!element) return;
    const measure = () => setSize([element.clientWidth, element.clientHeight]);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    const zoom = (event: WheelEvent) => {
      event.preventDefault();
      const box = element.getBoundingClientRect();
      const at: Vec2 = [event.clientX - box.left, event.clientY - box.top];
      setChosen(zoomedAt(latest.current, Math.exp(-event.deltaY * WHEEL_ZOOM), at));
    };
    element.addEventListener("wheel", zoom, { passive: false });
    return () => {
      observer.disconnect();
      element.removeEventListener("wheel", zoom);
    };
  }, [pane]);

  const fit = useCallback(() => setChosen(undefined), []);
  const zoomBy = useCallback(
    (factor: number) => setChosen(zoomedAt(latest.current, factor, [size[0] / 2, size[1] / 2])),
    [size],
  );

  const panHandlers = {
    onPointerDown: (event: PointerEvent<Element>) => {
      if (event.button === 0) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      drag.current = [event.clientX, event.clientY];
    },
    onPointerMove: (event: PointerEvent<Element>) => {
      const from = drag.current;
      if (!from) return;
      const { left, top, perPixel } = latest.current;
      const moved: Vec2 = [event.clientX - from[0], event.clientY - from[1]];
      setChosen({ left: left - moved[0] * perPixel, top: top + moved[1] * perPixel, perPixel });
      drag.current = [event.clientX, event.clientY];
    },
    onPointerUp: () => {
      drag.current = undefined;
    },
    onPointerCancel: () => {
      drag.current = undefined;
    },
    onContextMenu: (event: { preventDefault(): void }) => event.preventDefault(),
  };

  return { view, size, fit, zoomBy, panHandlers };
}
