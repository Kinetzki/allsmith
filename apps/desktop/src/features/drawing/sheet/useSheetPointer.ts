import { type PointerEvent, useCallback, useEffect, useRef, useState } from "react";

import type { Drawing, RenderedSheet, ViewId } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { chooseTool, commit, type DrawingTool, editor, place, selectItem, type SheetItem } from "../editor";
import { originOf } from "../model/axes";
import { allowedShift, dimensionAt, moveItem, noteAt, pointTo, viewAt } from "../model/commands";
import { isSameEdge, pickEdge } from "../model/dimensions";
import type { ViewEdge } from "../model/edges";
import { cutPosition } from "../model/sections";
import { type Box, contains } from "./geometry";
import { type SheetView, toPaper } from "./useSheetView";

const DRAG_START = 3;
/** How wide an edge is for the pointer, in pixels. */
export const EDGE_REACH = 9;

/** Whether something follows the pointer. If not, the sheet is not drawn again for every step of it. */
const hasGhost = ({ type }: DrawingTool) => type !== "select" && type !== "dimension" && type !== "leader";

interface Drag {
  item: SheetItem;
  from: Vec2;
  /** Missing until the pointer moved far enough to mean it. */
  by: Vec2 | undefined;
}

interface Scene {
  drawing: Drawing;
  sheet: RenderedSheet | undefined;
  view: SheetView;
  boxes: Map<ViewId, Box>;
}

export interface Moving {
  item: SheetItem;
  shift: Vec2;
}

/** Placing, selecting and dragging on the sheet with the left button. */
export function useSheetPointer({ drawing, sheet, view, boxes }: Scene) {
  const [pointer, setPointer] = useState<Vec2 | null>(null);
  const [moving, setMoving] = useState<Moving | null>(null);
  const drag = useRef<Drag>(undefined);

  // The moved item stays where it was dropped until the sheet shows it there.
  useEffect(() => setMoving(null), [sheet]);

  const locate = (event: PointerEvent<Element>): Vec2 => {
    const box = event.currentTarget.getBoundingClientRect();
    return toPaper(view, [event.clientX - box.left, event.clientY - box.top]);
  };

  const applyTool = (at: Vec2) => {
    const { tool } = editor.get();
    if (tool.type === "dimension") {
      void place(sheet && dimensionAt(drawing, sheet, tool, at));
    } else if (tool.type === "note") {
      void place(sheet && noteAt(drawing, sheet, tool, at, (EDGE_REACH / 2) * view.perPixel));
    } else if (tool.type === "section_view" && tool.cut.at === undefined) {
      const box = boxes.get(tool.parent);
      const origin = originOf(sheet, tool.parent);
      if (!box || !origin || !sheet || !contains(box, at)) return;
      const { scale } = sheet.sheet;
      const inView: Vec2 = [(at[0] - origin[0]) / scale, (at[1] - origin[1]) / scale];
      chooseTool({ ...tool, cut: { ...tool.cut, at: cutPosition(tool.cut.line, inView) } });
    } else {
      void place(viewAt(drawing, sheet, tool, at));
    }
  };

  const itemAt = (event: PointerEvent<Element>, at: Vec2): SheetItem | null => {
    const named = (name: string) => (event.target as Element).closest(`[${name}]`)?.getAttribute(name);
    const [dimension, note, instance] = [named("data-dimension"), named("data-note"), named("data-part-number")];
    if (dimension) return { type: "dimension", id: dimension };
    if (note) return { type: "note", id: note };
    const shownIn = named("data-view");
    if (instance && shownIn) return { type: "part_number", id: instance, view: shownIn };
    const hit = [...boxes].filter(([, box]) => contains(box, at));
    const [smallest] = hit.sort(([, a], [, b]) => a.width * a.height - b.width * b.height);
    return smallest ? { type: "view", id: smallest[0] } : null;
  };

  const onPointerDown = (event: PointerEvent<Element>) => {
    if (event.button !== 0) return;
    const at = locate(event);
    if (editor.get().tool.type !== "select") {
      applyTool(at);
      return;
    }
    const item = itemAt(event, at);
    selectItem(item);
    if (!item) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { item, from: at, by: undefined };
  };

  const onPointerMove = (event: PointerEvent<Element>) => {
    const at = locate(event);
    if (hasGhost(editor.get().tool)) setPointer(at);
    const active = drag.current;
    if (!active || !sheet) return;
    const by: Vec2 = [at[0] - active.from[0], at[1] - active.from[1]];
    if (!active.by && Math.hypot(...by) < DRAG_START * view.perPixel) return;
    active.by = by;
    setMoving({ item: active.item, shift: allowedShift(drawing, sheet, active.item, by) });
  };

  const onPointerUp = () => {
    const active = drag.current;
    drag.current = undefined;
    if (!active?.by || !sheet) return;
    const command = moveItem(drawing, sheet, active.item, active.by);
    if (!command) {
      setMoving(null);
      return;
    }
    void commit(command).then((done) => {
      if (!done) setMoving(null);
    });
  };

  const onPointerCancel = () => {
    drag.current = undefined;
    setMoving(null);
  };

  const onPickEdge = useCallback(
    (viewId: ViewId, edge: ViewEdge): boolean => {
      const { tool } = editor.get();
      if (tool.type === "leader") void place(sheet && pointTo(drawing, sheet, tool.note, viewId, edge));
      if (tool.type !== "dimension" && tool.type !== "note") return true;
      const picks = tool.view === viewId ? tool.picks : [];
      if (tool.type === "dimension") {
        chooseTool({ ...tool, view: viewId, picks: tool.round === "hole" ? [edge] : pickEdge(picks, edge) });
        return true;
      }
      const isPicked = picks.some((pick) => isSameEdge(pick, edge));
      if (isPicked && tool.draft.type === "surface") return false;
      chooseTool({ ...tool, view: viewId, picks: isPicked ? [] : [edge] });
      return true;
    },
    [drawing, sheet],
  );

  return {
    pointer,
    moving,
    onPickEdge,
    handlers: { onPointerDown, onPointerMove, onPointerUp, onPointerCancel, onPointerLeave: () => setPointer(null) },
  };
}
