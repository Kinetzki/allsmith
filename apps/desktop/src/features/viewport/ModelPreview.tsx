import "./viewport.css";

import { useEffect, useRef } from "react";

import type { ShownModel } from "../../shared/contract";
import { whyNoBody } from "../../shared/model/boxes";
import { CanvasFrame } from "../../shared/renderer/CanvasFrame";
import { OVER_PICTURE } from "../../shared/renderer/overPicture";
import type { CreateRenderer } from "../../shared/renderer/types";
import type { Pointing } from "../../shared/renderer/useCanvasNavigation";
import { useRenderer } from "../../shared/renderer/useRenderer";
import { createWasmRenderer } from "../../shared/renderer/wasm";
import { bodiesOfItems } from "./useComponentPicking";
import { useNavigation } from "./useNavigation";
import { useScene } from "./useScene";
import { ViewportController } from "./ViewportController";

interface ModelPreviewProps {
  model: ShownModel;
  name: string;
  /** Components of a board to light up, such as `component:<id>`. */
  lit?: readonly string[] | undefined;
  createRenderer?: CreateRenderer;
}

const NOTHING_TO_SELECT: Pointing = { hoverAt: () => {}, clearHover: () => {}, clickAt: () => {} };
const NONE: string[] = [];

/** A model that can be looked at from all sides, and nothing more. */
export function ModelPreview({ model, name, lit = NONE, createRenderer = createWasmRenderer }: ModelPreviewProps) {
  const pane = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const rendering = useRenderer(canvas, createRenderer, ViewportController);
  const { controller } = rendering;
  const { failure, isEmpty, withoutBody, updates } = useScene(controller, model, { canSelect: false });
  const navigation = useNavigation(pane, controller, NOTHING_TO_SELECT);

  // With every picture again, because the renderer drops highlights on replaced bodies.
  useEffect(() => {
    if (controller) controller.highlight(undefined, bodiesOfItems(lit, controller));
  }, [controller, lit, updates]);

  // A model is framed when it is chosen. One without a body is framed when it gets its first.
  useEffect(() => (isEmpty ? () => controller?.fit() : undefined), [controller, isEmpty]);

  return (
    <CanvasFrame
      {...{ pane, canvas, rendering }}
      className="vp-pane vp-preview"
      name="The preview"
      aria-label={`3D preview of ${name}`}
      controls={null}
      failure={failure ? `The model could not be refreshed. ${failure.message}` : undefined}
      withoutIt="The export works without it."
      {...navigation}
    >
      {controller && isEmpty && !failure && (
        <p className="vp-empty" {...OVER_PICTURE}>
          {withoutBody ? whyNoBody(withoutBody) : "The part has no body yet."}
        </p>
      )}
    </CanvasFrame>
  );
}
