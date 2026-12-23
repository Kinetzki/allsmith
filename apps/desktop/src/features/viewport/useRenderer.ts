import { type RefObject, useEffect, useState } from "react";

import { sentence } from "../../shared/ipc/failure";
import type { CreateRenderer } from "./renderer/types";
import { ViewportController } from "./ViewportController";

type RendererState =
  | { type: "starting" }
  | { type: "ready"; controller: ViewportController }
  /** Drawing failed. The renderer is kept until the next attempt, and its last picture with it. */
  | { type: "stopped"; reason: string }
  | { type: "unavailable"; reason: string };

/** Starts the renderer on a canvas, keeps its size right and notices when it fails. */
export function useRenderer(canvas: RefObject<HTMLCanvasElement | null>, create: CreateRenderer) {
  const [state, setState] = useState<RendererState>({ type: "starting" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    let controller: ViewportController | undefined;
    let isGone = false;
    const fitToElement = () => {
      controller?.resize(element.clientWidth, element.clientHeight, window.devicePixelRatio);
    };
    const observer = new ResizeObserver(fitToElement);
    const failAs = (type: "stopped" | "unavailable") => (cause: unknown) => {
      if (isGone) return;
      console.error("The 3D view cannot be drawn.", cause);
      setState({ type, reason: sentence(cause instanceof Error ? cause.message : String(cause)) });
    };

    create(element, () => controller?.invalidate()).then((renderer) => {
      if (isGone) return renderer.free();
      controller = new ViewportController(renderer, failAs("stopped"));
      // Another scaling of the display changes only the device pixels.
      observer.observe(element, { box: "device-pixel-content-box" });
      fitToElement();
      setState({ type: "ready", controller });
    }, failAs("unavailable"));
    return () => {
      isGone = true;
      observer.disconnect();
      controller?.dispose();
      setState({ type: "starting" });
    };
  }, [canvas, create, attempt]);

  return { state, attempt, retry: () => setAttempt(attempt + 1) };
}
