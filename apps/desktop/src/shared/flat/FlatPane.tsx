import "./flat.css";

import { type ReactNode, useEffect, useMemo, useRef } from "react";

import type { SceneRequest } from "../contract";
import { CanvasFrame } from "../renderer/CanvasFrame";
import { OVER_PICTURE } from "../renderer/overPicture";
import { useRenderer } from "../renderer/useRenderer";
import { createWasmFlatRenderer } from "../renderer/wasm";
import { useItemSelection } from "../state/itemSelection";
import { useIsActivePane } from "../state/pane";
import { ErrorNote, IconButton, Settling } from "../ui";
import { FlatController, type SightMemory } from "./FlatController";
import { PlacedPopup, type Popup } from "./PlacedPopup";
import { PointerPosition } from "./PointerPosition";
import type { FlatTool } from "./tool";
import { useFlatNavigation } from "./useFlatNavigation";
import { useFlatScene } from "./useFlatScene";
import { LOOKING, type Shown, useFlatTool } from "./useFlatTool";
import { WordsOverlay } from "./WordsOverlay";

interface FlatPaneProps extends Shown {
  request: SceneRequest;
  /** What is shown, by its name. */
  label: string;
  /** Says so when there is nothing to see, or what is missing. */
  emptyHint: ReactNode;
  /** Whether the app is still working out a part of the picture. */
  isSettling?: boolean;
  /** What the pointer and the keys do. Without one, things can only be selected. */
  tool?: FlatTool;
  /** What stays as it is while everything else is dimmed. */
  lit?: string[] | undefined;
  /** Distance of the points of a grid in millimetres, to show it. */
  grid?: number;
  /** What became of the last thing that was tried, such as why it was refused. */
  note?: string | undefined;
  /** Above the button of the view itself, in the upper right corner. */
  controls?: ReactNode;
  /** What the open tool has to be told, such as a name. In the upper left corner. */
  options?: ReactNode;
  /** Something to choose from right where it matters. */
  popup?: Popup | undefined;
  /** Where the picture was left the last time. Without one, it always begins with all of it. */
  memory?: SightMemory;
}

/** Shows a page or a board. */
export function FlatPane(props: FlatPaneProps) {
  const { request: wanted, label, has, withParts, emptyHint, isSettling, lit, grid, note } = props;
  const { controls, options, popup, memory } = props;
  // The tools reach for the selection themselves, which is that of another pane while this one is only watched.
  const tool = useIsActivePane() && props.tool ? props.tool : LOOKING;
  const request = useSteady(wanted);
  const pane = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const rendering = useRenderer(canvas, createWasmFlatRenderer, FlatController);
  const { controller } = rendering;
  // Comes before the first picture, which begins there.
  useEffect(() => {
    if (memory) controller?.resume(memory);
  }, [controller]);
  const failure = useFlatScene(controller, request);
  const { onDoubleClick, hint: hintHere, ...pointing } = useFlatTool(controller, { request, has, withParts, tool });
  const navigation = useFlatNavigation(pane, controller, pointing);
  const hint = hintHere ?? tool.hint ?? emptyHint;
  const sought = useItemSelection((state) => state.sought);

  // After the effect that opens the page, because opening one forgets what was sought before.
  useEffect(() => {
    if (sought) controller?.lookAt(sought);
  }, [controller, sought]);
  // Also with a new request, because opening another page forgets what was lit.
  useEffect(() => controller?.light(lit ?? []), [controller, lit, request]);
  useEffect(() => controller?.setGrid(grid), [controller, grid]);

  return (
    <CanvasFrame
      {...{ pane, canvas, rendering }}
      className={tool.press ? "fl-pane fl-aiming" : "fl-pane"}
      name="The view"
      aria-label={label}
      controls={
        <>
          {controls}
          {controller && (
            <div className="cv-controls">
              <IconButton
                icon="fit"
                label={`Fit the ${request.type} in the window`}
                shortcut={request.type === "page" ? "F" : "Home"}
                onClick={() => controller.fit()}
              />
            </div>
          )}
          {note && <ErrorNote>{note}</ErrorNote>}
        </>
      }
      options={options}
      failure={failure ? `The ${request.type} could not be refreshed. ${failure.message}` : undefined}
      {...navigation}
      onDoubleClick={onDoubleClick}
    >
      {controller && <WordsOverlay controller={controller} />}
      {controller && popup && <PlacedPopup pane={pane} controller={controller} {...popup} />}
      {controller && hint && (
        <p className="fl-hint" {...OVER_PICTURE}>
          {hint}
        </p>
      )}
      {controller && <PointerPosition pane={pane} controller={controller} />}
      {controller && isSettling && <Settling />}
    </CanvasFrame>
  );
}

/** The same object as long as it asks for the same, because the app is asked again for every new one. */
function useSteady(request: SceneRequest): SceneRequest {
  const text = JSON.stringify(request);
  return useMemo(() => JSON.parse(text) as SceneRequest, [text]);
}
