import type { SyntheticEvent } from "react";

const stop = (event: SyntheticEvent) => event.stopPropagation();

/** For whatever lies over a picture and is used itself, so that the picture hears nothing of it. */
export const OVER_PICTURE = { onPointerDown: stop, onMouseDown: stop, onDoubleClick: stop };
