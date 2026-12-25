import { type RefObject, useEffect, useState } from "react";

import type { Vec2 } from "../geometry/vector";
import { positionIn } from "../renderer/useCanvasNavigation";
import { useProject } from "../state/session";
import { formatPosition } from "../units/length";
import type { FlatController } from "./FlatController";

interface PointerPositionProps {
  pane: RefObject<HTMLElement | null>;
  controller: FlatController;
}

/** Says where the pointer is. It listens on its own, so that nothing else is rendered again when it moves. */
export function PointerPosition({ pane, controller }: PointerPositionProps) {
  const units = useProject()?.units ?? "millimeters";
  const [at, setAt] = useState<Vec2>();

  useEffect(() => {
    const element = pane.current;
    if (!element) return;
    let pointer: Vec2 | undefined;
    const locate = () => setAt(pointer && controller.position(...pointer));
    const follow = (event: PointerEvent) => {
      pointer = positionIn(element, event);
      locate();
    };
    const leave = () => {
      pointer = undefined;
      locate();
    };
    element.addEventListener("pointermove", follow);
    element.addEventListener("pointerleave", leave);
    const stop = controller.onCamera(locate);
    return () => {
      element.removeEventListener("pointermove", follow);
      element.removeEventListener("pointerleave", leave);
      stop();
    };
  }, [pane, controller]);

  return at ? <p className="fl-position">{formatPosition(at, units)}</p> : null;
}
