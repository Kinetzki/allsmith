import { type RefObject, useEffect, useState } from "react";

import { sentence } from "../ipc/failure";
import type { Create } from "./types";

/** Owns a renderer and draws with it. */
interface CanvasController {
  resize(width: number, height: number, pixelRatio: number): void;
  invalidate(): void;
  dispose(): void;
}

type RendererState<C> =
  | { type: "starting" }
  | { type: "ready"; controller: C }
  /** Drawing failed. The renderer is kept until the next attempt, and its last picture with it. */
  | { type: "stopped"; reason: string }
  | { type: "unavailable"; reason: string };

export interface CanvasRendering<C> {
  state: RendererState<C>;
  /** While it can draw. */
  controller: C | undefined;
  /** A canvas stays with the graphics context it got first, so every attempt needs a new one. */
  attempt: number;
  retry(): void;
}

/** Starts the renderer on a canvas, keeps its size right and notices when it fails. */
export function useRenderer<R extends { free(): void }, C extends CanvasController>(
  canvas: RefObject<HTMLCanvasElement | null>,
  create: Create<R>,
  /** Takes over the renderer. `onLost` wants to know why when nothing can be drawn any more. */
  Controller: new (renderer: R, onLost: (reason: unknown) => void) => C,
): CanvasRendering<C> {
  const [state, setState] = useState<RendererState<C>>({ type: "starting" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    let controller: C | undefined;
    let isGone = false;
    const fitToElement = () => {
      controller?.resize(element.clientWidth, element.clientHeight, window.devicePixelRatio);
    };
    const observer = new ResizeObserver(fitToElement);
    const failAs = (type: "stopped" | "unavailable") => (cause: unknown) => {
      if (isGone) return;
      console.error("The view cannot be drawn.", cause);
      setState({ type, reason: sentence(cause instanceof Error ? cause.message : String(cause)) });
    };

    create(element, () => controller?.invalidate()).then((renderer) => {
      if (isGone) return renderer.free();
      controller = new Controller(renderer, failAs("stopped"));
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
  }, [canvas, create, Controller, attempt]);

  const controller = state.type === "ready" ? state.controller : undefined;
  return { state, controller, attempt, retry: () => setAttempt(attempt + 1) };
}
