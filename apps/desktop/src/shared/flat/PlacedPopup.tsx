import { type ReactNode, type RefObject, useEffect, useReducer } from "react";

import type { Vec2 } from "../geometry/vector";
import { OVER_PICTURE } from "../renderer/overPicture";
import type { FlatController } from "./FlatController";

export interface Popup {
  /** In millimetres. */
  at: Vec2;
  content: ReactNode;
}

interface PlacedPopupProps extends Popup {
  pane: RefObject<HTMLElement | null>;
  controller: FlatController;
}

/** Stands at a place of the page or board, and opens to the side where there is room. */
export function PlacedPopup({ pane, controller, at, content }: PlacedPopupProps) {
  const [, move] = useReducer((count: number) => count + 1, 0);
  useEffect(() => controller.onCamera(move), [controller]);
  const pixel = controller.pixelOf(at);
  if (!pixel) return null;
  const [left, top] = pixel;
  const { clientWidth: width = 0, clientHeight: height = 0 } = pane.current ?? {};
  const translate = `${left > width / 2 ? "-100%" : "0"} ${top > height / 2 ? "-100%" : "0"}`;
  return (
    <div className="fl-popup" style={{ left, top, translate }} {...OVER_PICTURE}>
      {content}
    </div>
  );
}
