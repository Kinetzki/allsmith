import "./viewport.css";

import { type ReactNode, useEffect, useMemo, useRef, useSyncExternalStore } from "react";

import type { ModelRef } from "../../shared/contract";
import type { Camera, Focus } from "../../shared/geometry/camera";
import { useSelection } from "../../shared/state/selection";
import type { DocumentRef } from "../../shared/state/workspace";
import { Button, ErrorNote } from "../../shared/ui";
import type { CreateRenderer } from "./renderer/types";
import { createWasmRenderer } from "./renderer/wasm";
import { useNavigation } from "./useNavigation";
import { usePicking } from "./usePicking";
import { useRenderer } from "./useRenderer";
import { useScene } from "./useScene";
import { ViewControls } from "./ViewControls";
import type { ViewportController } from "./ViewportController";

interface ViewportPaneProps {
  document: Extract<DocumentRef, { type: "part" | "assembly" }> | null;
  /** Drawn on top of the model, in step with the camera. */
  scenery?: ((camera: Camera) => ReactNode) | undefined;
  /** Like `scenery`, but takes the pointer, so that the model below cannot be picked. */
  overlay?: ((camera: Camera) => ReactNode) | undefined;
  /** What to do next, while there is nothing to see. */
  emptyHint?: string;
  /** The camera turns to this whenever it becomes a different object. */
  focus?: Focus | undefined;
  createRenderer?: CreateRenderer;
}

export function ViewportPane({
  document,
  scenery,
  overlay,
  emptyHint,
  focus,
  createRenderer = createWasmRenderer,
}: ViewportPaneProps) {
  const pane = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const { state: renderer, attempt, retry } = useRenderer(canvas, createRenderer);
  const controller = renderer.type === "ready" ? renderer.controller : undefined;
  const type = document?.type;
  const id = document?.id;
  const model = useMemo<ModelRef | null>(() => (type && id ? { type, id } : null), [type, id]);
  const { failure, isEmpty, updates } = useScene(controller, model);
  const picking = usePicking({ controller, document: model, updates, isCovered: overlay !== undefined });
  const navigation = useNavigation(pane, controller, picking);
  const prompt = useSelection((state) => state.request?.prompt);

  useEffect(() => {
    if (controller && focus) controller.lookAt(focus);
  }, [controller, focus]);

  return (
    <div className="vp-pane" ref={pane} role="application" aria-label="3D view" tabIndex={0} {...navigation}>
      {/* A canvas stays with the graphics context it got first, so every attempt needs a new one. */}
      <canvas key={attempt} ref={canvas} className="vp-canvas" />
      {controller && scenery && <CameraOverlay controller={controller} draw={scenery} />}
      {controller && overlay && <CameraOverlay controller={controller} draw={overlay} />}
      {/* Clicks on these controls must not reach the model below. */}
      <div className="vp-chrome" onPointerDown={(event) => event.stopPropagation()}>
        {controller && <ViewControls controller={controller} />}
        {prompt && <p className="vp-prompt">{prompt}</p>}
        {failure && <ErrorNote>The model could not be refreshed. {failure.message}</ErrorNote>}
        {renderer.type === "stopped" && (
          <>
            <ErrorNote>The 3D view stopped, so this picture may be out of date. {renderer.reason}</ErrorNote>
            <Button onClick={retry}>Try again</Button>
          </>
        )}
      </div>
      {renderer.type === "unavailable" && <NoRenderer reason={renderer.reason} onRetry={retry} />}
      {controller && isEmpty && !overlay && !failure && emptyHint && <p className="vp-empty">{emptyHint}</p>}
    </div>
  );
}

function CameraOverlay({ controller, draw }: { controller: ViewportController; draw(camera: Camera): ReactNode }) {
  return draw(useSyncExternalStore(controller.onCamera, controller.getCamera));
}

function NoRenderer({ reason, onRetry }: { reason: string; onRetry(): void }) {
  return (
    <div className="vp-message" role="alert">
      <h2>The 3D view is not available</h2>
      <p>It needs WebGPU or WebGL2. Updating the graphics driver usually helps. The panels keep working.</p>
      <p className="vp-reason">{reason}</p>
      <Button onClick={onRetry}>Try again</Button>
    </div>
  );
}
