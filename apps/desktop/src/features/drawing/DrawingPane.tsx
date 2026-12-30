import "./drawing.css";

import { useEffect, useMemo, useRef } from "react";

import type { Drawing, RenderedSheet } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { useIsActivePane } from "../../shared/state/pane";
import { ErrorNote, IconButton } from "../../shared/ui";
import { type DrawingTool, resetEditor, type SheetItem, useEditor } from "./editor";
import { originOf } from "./model/axes";
import { isSameEdge } from "./model/dimensions";
import type { ViewEdge } from "./model/edges";
import { movesWith } from "./model/placing";
import { boxOf } from "./sheet/geometry";
import { DimensionShapes } from "./sheet/DimensionShapes";
import { EdgeTargets } from "./sheet/EdgeTargets";
import { Ghost } from "./sheet/Ghost";
import { SheetBorder } from "./sheet/SheetBorder";
import { useSheetPointer } from "./sheet/useSheetPointer";
import { useSheetView } from "./sheet/useSheetView";
import { ViewShapes } from "./sheet/ViewShapes";
import { useSheet, useSheetFailure, useSheetUpdates } from "./useSheet";
import { useViewGeometry } from "./useViewGeometry";

const UNMOVED: Vec2 = [0, 0];
const EDGE_REACH = 9;

/** The sheet as it will be exported, with everything that can be done to it by pointer. */
export function DrawingPane({ drawing }: { drawing: Drawing }) {
  const isActive = useIsActivePane();
  const pane = useRef<HTMLDivElement>(null);
  useSheetUpdates(drawing.id);
  const sheet = useSheet(drawing.id);
  const failure = useSheetFailure(drawing.id);
  const { tool, selected } = useEditor((state) => state);
  const geometry = useViewGeometry(drawing, sheet, tool.type === "dimension");
  const { view, size, fit, zoomBy, panHandlers } = useSheetView(pane, sheet?.sheet ?? drawing.sheet);
  const boxes = useMemo(() => new Map(sheet?.views.map((shown) => [shown.id, boxOf(shown)])), [sheet]);
  const pointing = useSheetPointer({ drawing, sheet, view, boxes });
  const { pointer, moving } = pointing;

  useEffect(() => (isActive ? resetEditor : undefined), [drawing.id, isActive]);

  const shiftOf = ({ type, id }: SheetItem): Vec2 => {
    if (moving?.item.type !== type) return UNMOVED;
    const isMoved = type === "view" ? movesWith(drawing, moving.item.id, id) : moving.item.id === id;
    return isMoved ? moving.shift : UNMOVED;
  };
  const picks = tool.type === "dimension" ? tool.picks : [];
  const isCallout = tool.type === "dimension" && tool.round === "hole";
  // The arcs of rounded corners would only be in the way of a callout.
  const isOffered = (edge: ViewEdge) => !isCallout || edge.isClosed || picks.some((pick) => isSameEdge(pick, edge));
  const pickable = [...geometry.views].map(([id, { edges, origin }]) => ({
    id,
    geometry: { origin, edges: edges.filter(isOffered) },
  }));
  const hasEdges = pickable.some(({ geometry }) => geometry.edges.length > 0);
  const hint = hintFor(tool, sheet, hasEdges || (geometry.isLoading ? undefined : false));
  const { height } = sheet?.sheet ?? drawing.sheet;
  const area = [view.left, height - view.top, size[0] * view.perPixel, size[1] * view.perPixel].join(" ");

  return (
    <div className="dw-pane" ref={pane} {...panHandlers}>
      <svg
        className={tool.type === "select" ? "dw-canvas" : "dw-canvas dw-placing"}
        viewBox={area}
        role="group"
        aria-label={`Sheet of ${drawing.name}`}
        {...pointing.handlers}
      >
        <g transform={`matrix(1 0 0 -1 0 ${height})`}>
          {sheet && <SheetBorder sheet={sheet} />}
          {sheet?.views.map((shown) => {
            const [x, y] = shiftOf({ type: "view", id: shown.id });
            const box = boxes.get(shown.id) ?? boxOf(shown);
            const isSelected = selected?.type === "view" && selected.id === shown.id;
            return (
              <g key={shown.id} transform={`translate(${x} ${y})`} data-view={shown.id}>
                {isSelected && <rect className="dw-selection" {...box} />}
                <ViewShapes view={shown} box={box} />
                {shown.outcome.type === "drawn" &&
                  shown.outcome.dimensions.map((dimension) => (
                    <DimensionShapes
                      key={dimension.id}
                      dimension={dimension}
                      isSelected={selected?.type === "dimension" && selected.id === dimension.id}
                      shift={shiftOf({ type: "dimension", id: dimension.id })}
                    />
                  ))}
              </g>
            );
          })}
          {sheet &&
            tool.type === "dimension" &&
            pickable.map(({ id, geometry }) => (
              <EdgeTargets
                key={id}
                geometry={geometry}
                scale={sheet.sheet.scale}
                picks={tool.view === id ? picks : []}
                reach={EDGE_REACH * view.perPixel}
                onPick={(edge) => pointing.onPickEdge(id, edge)}
              />
            ))}
          {sheet && pointer && (
            <Ghost {...{ tool, sheet, pointer, boxes }} />
          )}
        </g>
      </svg>
      <div className="dw-chrome">
        <div className="dw-controls ui-toolbar" role="toolbar" aria-label="Sheet view">
          <IconButton icon="zoom_out" label="Zoom out" onClick={() => zoomBy(1 / 1.25)} />
          <IconButton icon="zoom_in" label="Zoom in" onClick={() => zoomBy(1.25)} />
          <IconButton icon="fit" label="Fit the sheet in the window" onClick={fit} />
        </div>
        {hint && <p className="dw-hint">{hint}</p>}
        {failure && <ErrorNote>The sheet could not be drawn. {failure.message}</ErrorNote>}
        {geometry.failure && <ErrorNote>The model&apos;s edges could not be read. {geometry.failure.message}</ErrorNote>}
      </div>
      {!sheet && !failure && <p className="dw-message">Drawing the sheet…</p>}
      {sheet?.views.length === 0 && tool.type === "select" && (
        <p className="dw-message">Place a base view to start.</p>
      )}
    </div>
  );
}

/** Whether there are edges is not known while they are on their way. */
function hintFor(
  tool: DrawingTool,
  sheet: RenderedSheet | undefined,
  hasEdges: boolean | undefined,
): string | undefined {
  switch (tool.type) {
    case "select":
      return undefined;
    case "base_view":
      return tool.model ? "Click where the view goes." : "Choose what to show in the panel.";
    case "projected_view":
      return "Click beside the view.";
    case "section_view":
      if (tool.cut.at !== undefined) return "Click where the section goes.";
      return originOf(sheet, tool.parent)
        ? "Click where the view is cut."
        : "Enter the position of the cut in the panel.";
    case "dimension": {
      const isHole = tool.round === "hole";
      if (tool.picks.length === 1 && !isHole) return "Pick a second edge, or click where the text goes.";
      if (tool.picks.length > 0) return "Click where the text goes.";
      if (hasEdges === undefined) return undefined;
      if (hasEdges) return isHole ? "Pick the round edge of a hole." : "Pick an edge in a view.";
      return `No ${isHole ? "round edges" : "edges"} can be picked on this sheet.`;
    }
  }
}
