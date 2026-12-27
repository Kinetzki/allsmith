import type { SyntheticEvent } from "react";

const stop = (event: SyntheticEvent) => event.stopPropagation();

/** For whatever lies over a picture and is used itself, so that the picture hears nothing of it. */
export const OVER_PICTURE = { onPointerDown: stop, onMouseDown: stop, onDoubleClick: stop };

/** Whether this is a picture that a `CanvasFrame` holds. It gets the focus when it is pressed. */
export const isPicture = (target: EventTarget | null): boolean =>
  target instanceof Element && target.classList.contains("cv-pane");
