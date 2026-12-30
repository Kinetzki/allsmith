import "./sketch.css";

import { useMemo } from "react";

import type { Camera, PlaneFrame } from "../../shared/geometry/camera";
import type { Vec2 } from "../../shared/geometry/vector";
import { useRoutedBoard } from "../../shared/state/routing";
import { useSelection } from "../../shared/state/selection";
import { useProject } from "../../shared/state/session";
import { type SketchRef, useEditor } from "./editor";
import { ruleEntities } from "./model/constraints";
import { layoutDimension } from "./model/dimensions";
import { outline } from "./model/drafting";
import type { Figure } from "./model/figure";
import { type SketchView, sketchView } from "./model/view";
import { isWishTool, optionsIn, takesCurves, wishAt } from "./model/wishes";
import { ConstraintMarks } from "./overlay/ConstraintMarks";
import { DimensionInput } from "./overlay/DimensionInput";
import { DimensionMarks } from "./overlay/DimensionMarks";
import { EntityShapes, path } from "./overlay/EntityShapes";
import { DxfAtPointer, DxfOptions } from "./overlay/InsertingDxf";
import { ProposedShapes } from "./overlay/ProposedShapes";
import { TakingEdges } from "./overlay/TakingEdges";
import { usePointer } from "./overlay/usePointer";
import { useProposal } from "./overlay/useProposal";
import { WishOptions } from "./overlay/WishOptions";
import { type OpenSketch, useSketch } from "./useSketch";

interface SketchOverlayProps {
  target: SketchRef;
  plane: PlaneFrame;
  camera: Camera;
}

/** Draws the open sketch over the model and edits it with the pointer. */
export function SketchOverlay({ target, plane, camera }: SketchOverlayProps) {
  const open = useSketch(target);
  const view = useMemo(() => sketchView(camera, plane), [camera, plane]);
  return open ? <Overlay key={open.feature} open={open} view={view} camera={camera} /> : null;
}

function Overlay({ open, view, camera }: { open: OpenSketch; view: SketchView; camera: Camera }) {
  const { figure, sketch } = open;
  const units = useProject()?.units ?? "millimeters";
  const editing = useEditor((state) => state);
  const { tool: chosen, selected, draft, input } = editing;
  const isPicking = useSelection((state) => state.request !== null);
  const tool = isPicking || chosen === "take_edges" ? "select" : chosen;
  const dxf = tool === "insert_dxf" ? editing.dxf : null;
  const isLocked = useRoutedBoard({ type: "sketch", part: open.part, feature: open.feature }) !== undefined;
  const { pointer, hovered, handlers } = usePointer(open, view, units, isLocked);
  const situation = { ...editing, figure, options: optionsIn(units, editing.options) };
  const wish = isWishTool(tool) && pointer ? wishAt(tool, pointer, situation) : undefined;
  const { preview, refusal } = useProposal(open, wish);
  const conflicts = [...editing.conflicts, ...(preview?.dropped ?? [])];
  const centre = useMemo(() => middleOf(figure, view), [figure, view]);
  const conflicting = useMemo(() => {
    const rules = sketch.constraints.filter(({ id }) => editing.conflicts.includes(id));
    return new Set(rules.flatMap(({ rule }) => ruleEntities(rule)));
  }, [sketch, editing.conflicts]);
  const going = useMemo(() => new Set<string>(preview?.replaced), [preview]);

  const inputAt = input && inView(layoutDimension(input.rule, figure, view.toScreen, centre)?.label ?? centre, camera);
  const showsSnap = tool !== "select" && !(isWishTool(tool) && takesCurves(tool));
  const snapped = showsSnap && pointer?.snap ? view.toScreen(pointer.at) : undefined;
  return (
    <div className="sk-overlay">
      <svg
        className={tool === "select" ? "sk-canvas" : "sk-canvas sk-drawing"}
        width={camera.width}
        height={camera.height}
        role="group"
        aria-label={`Sketch ${open.name}`}
        {...handlers}
      >
        <rect className="sk-ground" width={camera.width} height={camera.height} />
        <Origin view={view} />
        <EntityShapes {...{ figure, view, selected, conflicting, going }} hovered={isPicking ? undefined : hovered} />
        <g pointerEvents={isPicking || tool !== "select" ? "none" : undefined}>
          <ConstraintMarks {...{ sketch, figure, view, selected, conflicts }} />
          <DimensionMarks {...{ sketch, figure, view, centre, units, selected, conflicts, isLocked }} />
        </g>
        {preview && <ProposedShapes {...{ open, view, preview }} />}
        {dxf && pointer && (
          <DxfAtPointer drawing={dxf.drawing} at={pointer.at} view={view} construction={editing.construction} />
        )}
        {tool !== "select" && tool !== "insert_dxf" && !isWishTool(tool) && pointer && (
          <path className="sk-draft" d={path(outline(tool, draft, pointer, view.perPixel), view)} />
        )}
        {snapped && <circle className="sk-snap" cx={snapped[0]} cy={snapped[1]} r={6} />}
      </svg>
      {isWishTool(tool) && <WishOptions key={tool} {...{ tool, units, refusal }} />}
      {dxf && <DxfOptions target={open} dxf={dxf} units={units} />}
      {chosen === "take_edges" && <TakingEdges part={open.part} feature={open.feature} />}
      {input && inputAt && (
        <DimensionInput key={JSON.stringify(input.rule)} target={open} input={input} at={inputAt} units={units} />
      )}
    </div>
  );
}

/** Around the middle of a dimension's field, for the field and the message below it. */
const FIELD_SPACE = { side: 124, above: 20, below: 90 };

/** A field outside the view could not be seen, and focusing it there would scroll what is drawn over the model. */
const inView = ([x, y]: Vec2, { width, height }: Camera): Vec2 => [
  Math.max(FIELD_SPACE.side, Math.min(x, width - FIELD_SPACE.side)),
  Math.max(FIELD_SPACE.above, Math.min(y, height - FIELD_SPACE.below)),
];

/** The sketch plane's own axes, long enough to cross the window. */
function Origin({ view }: { view: SketchView }) {
  const reach = view.perPixel * 5000;
  return (
    <g className="sk-origin">
      <path className="sk-axis-u" d={path([[-reach, 0], [reach, 0]], view)} />
      <path className="sk-axis-v" d={path([[0, -reach], [0, reach]], view)} />
    </g>
  );
}

function middleOf(figure: Figure, view: SketchView): Vec2 {
  const points = figure.shapes.flatMap((shape) => {
    const at = shape.type === "point" ? view.toScreen(shape.at) : undefined;
    return at ? [at] : [];
  });
  const middle = (axis: 0 | 1) => {
    const values = points.map((point) => point[axis]);
    return (Math.min(...values) + Math.max(...values)) / 2;
  };
  return points.length > 0 ? [middle(0), middle(1)] : (view.toScreen([0, 0]) ?? [0, 0]);
}
