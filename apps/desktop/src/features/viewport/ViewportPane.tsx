import "./viewport.css";

import { type ReactNode, useEffect, useMemo, useRef, useSyncExternalStore } from "react";

import type { ShownModel } from "../../shared/contract";
import type { Camera, Focus } from "../../shared/geometry/camera";
import { CanvasFrame } from "../../shared/renderer/CanvasFrame";
import type { CreateRenderer } from "../../shared/renderer/types";
import { useRenderer } from "../../shared/renderer/useRenderer";
import { createWasmRenderer } from "../../shared/renderer/wasm";
import { useSelection } from "../../shared/state/selection";
import { ExplodedSlider, ExplodedSwitch } from "./exploded/ExplodedControls";
import { PointedName, usePointedName } from "./exploded/pointedName";
import { useExplodedView } from "./exploded/setting";
import { useNavigation } from "./useNavigation";
import { usePicking } from "./usePicking";
import { useScene } from "./useScene";
import { ViewControls } from "./ViewControls";
import { ViewportController } from "./ViewportController";

interface ViewportPaneProps {
  document: ShownModel | null;
  /** Above the controls that every view has, in the upper right corner. */
  controls?: ReactNode;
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
  controls,
  scenery,
  overlay,
  emptyHint,
  focus,
  createRenderer = createWasmRenderer,
}: ViewportPaneProps) {
  const pane = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const rendering = useRenderer(canvas, createRenderer, ViewportController);
  const { controller } = rendering;
  const type = document?.type;
  const id = document?.id;
  const model = useMemo<ShownModel | null>(() => (type && id ? { type, id } : null), [type, id]);
  const exploded = useExplodedView(model);
  const share = exploded?.share;
  const { failure, isEmpty, updates } = useScene(controller, model, share);
  // A board by itself can only be looked at.
  const pickable = type === "board" ? null : model;
  const picking = usePicking({ controller, document: pickable, updates, isCovered: overlay !== undefined });
  const { pointed, naming } = usePointedName(controller, share === undefined ? null : model);
  const pointing = naming(picking);
  const navigation = useNavigation(pane, controller, pointing);
  const prompt = useSelection((state) => state.request?.prompt);

  useEffect(() => {
    if (controller && focus) controller.lookAt(focus);
  }, [controller, focus]);

  return (
    <CanvasFrame
      {...{ pane, canvas, rendering }}
      className="vp-pane"
      name="The 3D view"
      aria-label="3D view"
      controls={
        <>
          {controls}
          {controller && <ViewControls controller={controller} />}
          {controller && exploded && <ExplodedSwitch view={exploded} />}
          {prompt && <p className="vp-prompt">{prompt}</p>}
        </>
      }
      failure={failure ? `The model could not be refreshed. ${failure.message}` : undefined}
      {...navigation}
    >
      {controller && scenery && <CameraOverlay controller={controller} draw={scenery} />}
      {controller && overlay && <CameraOverlay controller={controller} draw={overlay} />}
      {controller && isEmpty && !overlay && !failure && emptyHint && <p className="vp-empty">{emptyHint}</p>}
      {controller && exploded && share !== undefined && (
        <ExplodedSlider
          {...{ controller, share }}
          onChange={exploded.pullTo}
          hasFailed={failure !== null}
          onPointerEnter={pointing.clearHover}
        />
      )}
      {controller && pointed && <PointedName pointed={pointed} camera={controller.getCamera()} />}
    </CanvasFrame>
  );
}

function CameraOverlay({ controller, draw }: { controller: ViewportController; draw(camera: Camera): ReactNode }) {
  return draw(useSyncExternalStore(controller.onCamera, controller.getCamera));
}
