import "./flat.css";

import { type ReactNode, useEffect, useRef, useState } from "react";

import { toFailure } from "../ipc/failure";
import { CanvasFrame } from "../renderer/CanvasFrame";
import { OVER_PICTURE } from "../renderer/overPicture";
import type { Pointing } from "../renderer/useCanvasNavigation";
import { useRenderer } from "../renderer/useRenderer";
import { createWasmFlatRenderer } from "../renderer/wasm";
import { FlatController } from "./FlatController";
import { useFlatNavigation } from "./useFlatNavigation";

/** There is nothing to point at, only to look closer. */
const LOOKING: Pointing = { hoverAt: () => undefined, clearHover: () => undefined, clickAt: () => undefined };

interface PicturePaneProps {
  /** As the app encodes it. Nothing until it is there. */
  picture: Uint8Array | undefined;
  /** What is shown, by its name. */
  label: string;
  /** As long as this is the same, another picture only renews the last one, and one goes on looking at the same place. */
  view?: string;
  /** The item that stands out. */
  marked?: string | undefined;
  /** Makes the items something to click on. */
  onPick?(item: string): void;
  /** In the upper left corner. */
  options?: ReactNode;
}

/** Shows a picture that belongs to no page or board, such as a symbol of the library. */
export function PicturePane({ picture, label, view, marked, onPick, options }: PicturePaneProps) {
  const pane = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const rendering = useRenderer(canvas, createWasmFlatRenderer, FlatController);
  const { controller } = rendering;
  const [failure, setFailure] = useState<string>();
  const [hovered, setHovered] = useState<string>();
  const shownView = useRef<string>(undefined);

  const picking: Pointing | undefined = onPick && {
    hoverAt: (x, y) => setHovered(controller?.pick(x, y)),
    clearHover: () => setHovered(undefined),
    clickAt: (x, y) => {
      const item = controller?.pick(x, y);
      if (item) onPick(item);
    },
  };
  const navigation = useFlatNavigation(pane, controller, picking ?? LOOKING);

  useEffect(() => {
    if (!controller || !picture) return;
    const isRenewal = view !== undefined && view === shownView.current;
    shownView.current = view;
    try {
      controller.showPicture(picture, isRenewal);
      setFailure(undefined);
    } catch (cause) {
      setFailure(`The picture cannot be shown. ${toFailure(cause).message}`);
    }
  }, [controller, picture]);

  // Comes after the picture, because another one forgets what stood out.
  useEffect(() => controller?.highlight(hovered, marked ? [marked] : []), [controller, picture, hovered, marked]);

  return (
    <CanvasFrame
      {...{ pane, canvas, rendering, failure }}
      className="fl-pane"
      name="The picture"
      aria-label={label}
      controls={null}
      {...navigation}
    >
      {options && (
        <div className="fl-options" {...OVER_PICTURE}>
          {options}
        </div>
      )}
    </CanvasFrame>
  );
}
