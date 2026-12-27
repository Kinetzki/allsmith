import type { KeyboardEvent, PointerEvent } from "react";

import type { Divider } from "../../shared/model/paneLayout";

const LEFT_BUTTON = 1;
const KEY_STEP = 0.05;

export const percent = (share: number) => `${share * 100}%`;

interface PaneDividerProps extends Omit<Divider, "split"> {
  label: string;
  /** `share` is what the first side is to get, also when that is too much or too little. */
  onMove(share: number): void;
}

/** Lies on the line between two sides of what it stands in. Dragging it gives one of them more room. */
export function PaneDivider({ label, direction, share, room, onMove }: PaneDividerProps) {
  const isUpright = direction === "row";
  const [start, length] = isUpright ? [room.left, room.width] : [room.top, room.height];
  const at = percent(start + length * share);

  const follow = ({ buttons, currentTarget, clientX, clientY }: PointerEvent<HTMLElement>) => {
    const whole = currentTarget.parentElement?.getBoundingClientRect();
    if (!whole || (buttons & LEFT_BUTTON) === 0) return;
    const pointer = isUpright ? (clientX - whole.left) / whole.width : (clientY - whole.top) / whole.height;
    onMove((pointer - start) / length);
  };
  const step = (event: KeyboardEvent) => {
    const [back, on] = isUpright ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
    if (event.key !== back && event.key !== on) return;
    event.preventDefault();
    onMove(share + (event.key === on ? KEY_STEP : -KEY_STEP));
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
      aria-label={label}
      aria-orientation={isUpright ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(share * 100)}
      tabIndex={0}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={follow}
      onKeyDown={step}
    />
  );
}
