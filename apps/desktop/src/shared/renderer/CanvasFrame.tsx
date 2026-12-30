import "./canvas.css";

import type { HTMLAttributes, ReactNode, RefObject } from "react";

import { Button, ErrorNote } from "../ui";
import { OVER_PICTURE } from "./overPicture";
import type { CanvasRendering } from "./useRenderer";

interface CanvasFrameProps extends HTMLAttributes<HTMLDivElement> {
  pane: RefObject<HTMLDivElement | null>;
  canvas: RefObject<HTMLCanvasElement | null>;
  rendering: CanvasRendering<unknown>;
  /** What the messages call it, such as "The 3D view". */
  name: string;
  /** In the upper right corner. Clicks on them do not reach the picture. */
  controls: ReactNode;
  /** In the upper left corner, such as what an open tool has to be told. */
  options?: ReactNode;
  /** Why the picture is older than the project. */
  failure: string | undefined;
  /** What can be done although nothing can draw the picture. */
  withoutIt?: string;
}

/** A canvas for pointer and keys. Its messages are shown over it, or in its place when nothing can draw it. */
export function CanvasFrame(props: CanvasFrameProps) {
  const { pane, canvas, rendering, name, controls, options, failure, className = "", children, ...others } = props;
  const { withoutIt = "The panels keep working.", ...rest } = others;
  const { state, attempt, retry } = rendering;
  return (
    <div className={`cv-pane ${className}`} ref={pane} role="application" tabIndex={0} {...rest}>
      <canvas key={attempt} ref={canvas} className="cv-canvas" />
      {children}
      {options && (
        <div className="cv-options" {...OVER_PICTURE}>
          {options}
        </div>
      )}
      {state.type === "unavailable" && (
        <div className="cv-message" role="alert">
          <h2>{name} is not available</h2>
          <p>It needs WebGPU or WebGL2. Updating the graphics driver usually helps. {withoutIt}</p>
          <p className="cv-reason">{state.reason}</p>
          <Button onClick={retry}>Try again</Button>
        </div>
      )}
      <div className="cv-chrome" {...OVER_PICTURE}>
        {controls}
        {failure && <ErrorNote>{failure}</ErrorNote>}
        {state.type === "stopped" && (
          <>
            <ErrorNote>
              {name} stopped, so this picture may be out of date. {state.reason}
            </ErrorNote>
            <Button onClick={retry}>Try again</Button>
          </>
        )}
      </div>
    </div>
  );
}
