import { type KeyboardEvent, type MouseEvent, type PointerEvent, type RefObject, useEffect, useRef } from "react";

/** In pixels. A press that moves no further is a click. */
export const CLICK_TOLERANCE = 4;
const WHEEL_ZOOM = 0.0015;
const KEY_ZOOM = 1.2;
const KEY_STEP = 24;
/** In a pointer event's `buttons`. */
const LEFT_BUTTON = 1;

type Position = [x: number, y: number];
type Move = (dx: number, dy: number) => void;

interface Camera {
  zoom(factor: number, x?: number, y?: number): void;
  fit(): void;
}

/** What the pointer does to the things in the picture. */
export interface Pointing {
  hoverAt(x: number, y: number): void;
  clearHover(): void;
  clickAt(x: number, y: number, extend: boolean): void;
  /** Every move, also one that moves the camera. Comes before all others. */
  pointerAt?(x: number, y: number, hasShift: boolean): void;
  /**
   * The left button goes down, for the first, second or third time in a row. Whoever wants to know that hears
   * neither of clicks nor of drags with this button.
   */
  pressAt?: ((x: number, y: number, count: number) => void) | undefined;
  /** For a drag with the left button that does not move the camera. */
  dragging?: Dragging;
}

interface Dragging {
  /** Where the button went down. Told once the pointer has moved far enough to mean it. */
  begin(x: number, y: number): void;
  follow(x: number, y: number): void;
  end(x: number, y: number): void;
  cancel(): void;
}

/** What differs from one kind of view to the other. `M` names what moves its camera. */
interface Steering<M extends string> {
  /** What a drag does that starts like this, if it moves the camera at all. */
  dragOf(start: { button: number; shiftKey: boolean }): M | undefined;
  arrowsOf(shiftKey: boolean): M;
  /** Asked first. Says whether it knew the key. `isRepeat` is for a key that is held down. */
  onKey?(key: string, isRepeat: boolean): boolean;
  /** Whether a key that would move the camera means something else here. Then it passes on. */
  isTaken?(key: string): boolean;
}

interface Drag<M> {
  pointer: number;
  button: number;
  mode: M | undefined;
  start: Position;
  last: Position;
  moved: boolean;
}

/** Pointer and keys over a canvas. The wheel zooms at the pointer, and a press without a drag is a click. */
export function useCanvasNavigation<M extends string>(
  pane: RefObject<HTMLElement | null>,
  controller: (Camera & Record<M, Move>) | undefined,
  { hoverAt, clearHover, clickAt, pointerAt, pressAt, dragging }: Pointing,
  { dragOf, arrowsOf, onKey, isTaken }: Steering<M>,
) {
  const drag = useRef<Drag<M>>(undefined);

  useEffect(() => {
    const element = pane.current;
    if (!element || !controller) return;
    const zoom = (event: WheelEvent) => {
      event.preventDefault();
      const [x, y] = positionIn(element, event);
      controller.zoom(Math.exp(-event.deltaY * WHEEL_ZOOM), x, y);
    };
    // React registers wheel listeners as passive, which cannot stop the page from scrolling.
    element.addEventListener("wheel", zoom, { passive: false });
    return () => element.removeEventListener("wheel", zoom);
  }, [pane, controller]);

  const press = (view: Camera & Record<M, Move>, { key, shiftKey, repeat }: KeyboardEvent): boolean => {
    if (onKey?.(key, repeat)) return true;
    if (isTaken?.(key)) return false;
    const direction = ARROWS[key];
    if (direction) view[arrowsOf(shiftKey)](direction[0] * KEY_STEP, direction[1] * KEY_STEP);
    else if (key === "+" || key === "=") view.zoom(KEY_ZOOM);
    else if (key === "-") view.zoom(1 / KEY_ZOOM);
    else if (key === "Home" || key.toLowerCase() === "f") view.fit();
    else return false;
    return true;
  };

  const move = (active: Drag<M>, [x, y]: Position) => {
    const [startX, startY] = active.start;
    const isBeginning = !active.moved && Math.hypot(x - startX, y - startY) > CLICK_TOLERANCE;
    active.moved ||= isBeginning;
    if (!active.moved) return;
    if (active.mode) {
      clearHover();
      controller?.[active.mode](x - active.last[0], y - active.last[1]);
    } else {
      if (isBeginning) dragging?.begin(startX, startY);
      dragging?.follow(x, y);
    }
    active.last = [x, y];
  };

  const release = (active: Drag<M>, at: Position, extend: boolean) => {
    drag.current = undefined;
    if (active.button !== 0) return;
    if (!active.moved) clickAt(...active.start, extend);
    else if (!active.mode) dragging?.end(...at);
  };

  return {
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (!controller || drag.current) return;
      const at = positionIn(event.currentTarget, event);
      const { button, pointerId } = event;
      const mode = dragOf(event);
      pointerAt?.(...at, event.shiftKey);
      if (button === 0 && !mode && pressAt) return;
      event.currentTarget.setPointerCapture(pointerId);
      drag.current = { pointer: pointerId, button, mode, start: at, last: at, moved: false };
    },
    // Comes right after the event above, which cannot tell a double click.
    onMouseDown: (event: MouseEvent<HTMLElement>) => {
      if (!controller || !pressAt || drag.current || event.button !== 0) return;
      pressAt(...positionIn(event.currentTarget, event), event.detail);
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      const at = positionIn(event.currentTarget, event);
      const active = drag.current;
      if (active && active.pointer !== event.pointerId) return;
      pointerAt?.(...at, event.shiftKey);
      if (!active) return hoverAt(...at);
      // While another button is down, letting go of the left one only shows up as a move.
      const isLetGo = active.moved && !active.mode && (event.buttons & LEFT_BUTTON) === 0;
      if (isLetGo) release(active, at, false);
      else move(active, at);
    },
    onPointerUp: (event: PointerEvent<HTMLElement>) => {
      const active = drag.current;
      if (active?.pointer !== event.pointerId) return;
      release(active, positionIn(event.currentTarget, event), event.ctrlKey || event.shiftKey || event.metaKey);
    },
    onPointerCancel: () => {
      if (drag.current?.moved && !drag.current.mode) dragging?.cancel();
      drag.current = undefined;
    },
    onPointerLeave: clearHover,
    onContextMenu: (event: { preventDefault(): void }) => event.preventDefault(),
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      if (!controller || event.ctrlKey || event.altKey || event.metaKey || event.target !== event.currentTarget) return;
      if (!press(controller, event)) return;
      event.preventDefault();
      event.stopPropagation();
    },
  };
}

const ARROWS: Record<string, Position> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** In CSS pixels from the upper left corner of the element. */
export function positionIn(element: Element, event: { clientX: number; clientY: number }): Position {
  const box = element.getBoundingClientRect();
  return [event.clientX - box.left, event.clientY - box.top];
}
