import type { KeyboardEvent, PointerEvent } from "react";

import type { Divider } from "../../shared/model/paneLayout";
import { moveDivider } from "../../shared/state/workspace";

const LEFT_BUTTON = 1;
const KEY_STEP = 0.05;

export const percent = (share: number) => `${share * 100}%`;

/** Lies on the line between two sides of the view. Dragging it gives one of them more room. */
export function PaneDivider({ split, direction, share, room }: Divider) {
  const isUpright = direction === "row";
  const [start, length] = isUpright ? [room.left, room.width] : [room.top, room.height];
  const at = percent(start + length * share);

  const follow = ({ buttons, currentTarget, clientX, clientY }: PointerEvent<HTMLElement>) => {
    const whole = currentTarget.parentElement?.getBoundingClientRect();
    if (!whole || (buttons & LEFT_BUTTON) === 0) return;
    const pointer = isUpright ? (clientX - whole.left) / whole.width : (clientY - whole.top) / whole.height;
    moveDivider(split, (pointer - start) / length);
  };
  const step = (event: KeyboardEvent) => {
    const [back, on] = isUpright ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
    if (event.key !== back && event.key !== on) return;
    event.preventDefault();
    moveDivider(split, share + (event.key === on ? KEY_STEP : -KEY_STEP));
  };

  return (
    <div
      className={`ap-divider ap-divider-${direction}`}
      style={
        isUpright
          ? { left: at, top: percent(room.top), height: percent(room.height) }
          : { top: at, left: percent(room.left), width: percent(room.width) }
      }
      role="separator"
      aria-label="Divider between views"
      aria-orientation={isUpright ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(share * 100)}
      tabIndex={0}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={follow}
      onKeyDown={step}
    />
  );
}
