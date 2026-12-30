import { type PointerEvent, useEffect, useRef, useState } from "react";

import type { DisplayUnits, SketchEdit } from "../../../shared/contract";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { backend } from "../../../shared/ipc/backend";
import { toFailure } from "../../../shared/ipc/failure";
import { selection } from "../../../shared/state/selection";
import { useSession } from "../../../shared/state/session";
import { carryOut, commit, draw, editor, putDxf, showFailure, type SketchRef, toggleSelected } from "../editor";
import { click, NO_DRAFT, turn, withoutLost } from "../model/drafting";
import { Pen } from "../model/drawing";
import type { Figure, SketchShape } from "../model/figure";
import { moveShape } from "../model/moving";
import { type Anchor, shapeAt, snap, snapToCurve } from "../model/snapping";
import type { SketchView } from "../model/view";
import { isWishTool, optionsIn, takesCurves, wishAt, type WishTool } from "../model/wishes";
import type { OpenSketch } from "../useSketch";

const DRAG_START = 3;
/** In a pointer event's `buttons`. */
const LEFT_BUTTON = 1;
const DRAW_LABELS = {
  line: "Draw line",
  arc: "Draw arc",
  circle: "Draw circle",
  rectangle: "Draw rectangle",
  point: "Draw point",
};

interface Drag {
  shape: SketchShape;
  /** As it was when the drag began. Moves are relative to it, not to the preview. */
  figure: Figure;
  from: Vec2;
  screen: Vec2;
  edits: SketchEdit[] | null;
}

/** Drawing, selecting and dragging with the left button. Other buttons move the camera. */
export function usePointer(open: OpenSketch, view: SketchView, units: DisplayUnits, isLocked: boolean) {
  const [pointer, setPointer] = useState<Anchor | null>(null);
  const drag = useRef<Drag>(undefined);
  /** Where a tool was used last, until the pointer leaves. A second click there would do the same thing twice. */
  const usedAt = useRef<Vec2>(undefined);
  const isUsedUp = (screen: Vec2) => usedAt.current !== undefined && distance2(usedAt.current, screen) < DRAG_START;
  const previewer = useRef(new Previewer());
  const { figure } = open;
  const isWaiting = useSession((state) => state.pending > 0);

  useEffect(() => {
    // Until the session has answered, the figure lacks what was drawn last.
    if (isWaiting) return;
    const { draft } = editor.get();
    const kept = withoutLost(draft, figure);
    if (kept !== draft) editor.set({ draft: kept });
  }, [figure, isWaiting]);

  const cancelDrag = () => {
    drag.current = undefined;
    previewer.current.stop();
  };
  useEffect(() => cancelDrag, []);

  const locate = (event: PointerEvent<Element>): { screen: Vec2; at: Vec2 } | undefined => {
    const box = event.currentTarget.getBoundingClientRect();
    const screen: Vec2 = [event.clientX - box.left, event.clientY - box.top];
    const at = view.toPlane(screen);
    return at && { screen, at };
  };

  const snapAt = (at: Vec2): Anchor => {
    const { tool } = editor.get();
    if (isWishTool(tool) && takesCurves(tool)) return snapToCurve(at, figure, view.perPixel);
    const sent = editor.get().sent.filter(({ id }) => !figure.byId.has(id));
    return snap(at, { ...figure, shapes: [...sent, ...figure.shapes] }, view.perPixel);
  };

  const release = (active: Drag) => {
    drag.current = undefined;
    if (!active.edits) return;
    void commit(open, active.edits, "Move sketch geometry").finally(() => {
      if (!drag.current) previewer.current.stop();
    });
  };

  const useTool = (tool: WishTool, { screen, at }: { screen: Vec2; at: Vec2 }) => {
    if (isUsedUp(screen)) return;
    const state = editor.get();
    const clicked = snapAt(at);
    const pen = new Pen(false);
    const situation = { ...state, figure, options: optionsIn(units, state.options) };
    const wish = wishAt(tool, clicked, situation, (anchor) => (anchor.snap ? pen.point(anchor) : anchor.at));
    const isFirstOfTwo = tool === "slot" && state.draft.anchors.length === 0;
    const draft = isFirstOfTwo ? { anchors: [clicked], turned: 0 } : wish ? NO_DRAFT : state.draft;
    editor.set({ draft, dropped: [], failure: null, conflicts: [] });
    if (!wish) return;
    usedAt.current = screen;
    setPointer(null);
    void carryOut(open, pen.edits, wish);
  };

  const onPointerDown = (event: PointerEvent<Element>) => {
    const { tool, draft, construction } = editor.get();
    // A form or a tool is asking for a shape of the model behind the sketch.
    if (selection.get().request || tool === "take_edges") return;
    const place = event.button === 0 ? locate(event) : undefined;
    if (!place) return;
    event.stopPropagation();
    if (tool === "insert_dxf") return void putDxf(open, snapAt(place.at).at);
    if (isWishTool(tool)) return useTool(tool, place);
    if (tool !== "select") {
      const { drawn, draft: next } = click(tool, draft, snapAt(place.at), construction);
      editor.set({ draft: next, failure: null, conflicts: [] });
      if (drawn) draw(open, drawn.edits, DRAW_LABELS[tool]);
      return;
    }
    const shape = shapeAt(place.at, figure, view.perPixel);
    const extend = event.ctrlKey || event.shiftKey;
    if (!shape) {
      if (!extend) editor.set({ selected: [], input: null });
      return;
    }
    toggleSelected(shape.id, extend);
    if (isLocked || moveShape(shape, place.at, place.at, figure).length === 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { shape, figure, from: place.at, screen: place.screen, edits: null };
  };

  const onPointerMove = (event: PointerEvent<Element>) => {
    const place = locate(event);
    if (!place) return;
    const active = drag.current;
    if (active) {
      event.stopPropagation();
      // While another button is down, letting go of the left one only shows up as a move.
      if ((event.buttons & LEFT_BUTTON) === 0) return release(active);
      const travelled = Math.hypot(place.screen[0] - active.screen[0], place.screen[1] - active.screen[1]);
      if (!active.edits && travelled < DRAG_START) return;
      active.edits = moveShape(active.shape, active.from, place.at, active.figure);
      previewer.current.show(open, active.edits);
      return;
    }
    if (isUsedUp(place.screen)) return;
    usedAt.current = undefined;
    const next = snapAt(place.at);
    if (pointer) editor.set(({ draft }) => ({ draft: turn(draft, pointer.at, next.at) }));
    setPointer(next);
  };

  const onPointerUp = (event: PointerEvent<Element>) => {
    const active = drag.current;
    if (!active || event.button !== 0) return;
    event.stopPropagation();
    release(active);
  };

  const hovered =
    pointer?.snap?.type === "point" || pointer?.snap?.type === "curve" ? pointer.snap.id : undefined;
  return {
    pointer,
    hovered,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onPointerCancel: cancelDrag,
      onPointerLeave: () => setPointer(null),
    },
  };
}

/** Asks for one preview at a time and skips positions that were overtaken meanwhile. */
class Previewer {
  private waiting: { target: SketchRef; edits: SketchEdit[] } | undefined;
  private isAsking = false;
  private round = 0;

  show(target: SketchRef, edits: SketchEdit[]): void {
    this.waiting = { target, edits };
    if (!this.isAsking) void this.ask();
  }

  stop(): void {
    this.waiting = undefined;
    this.round += 1;
    editor.set({ preview: null });
  }

  private async ask(): Promise<void> {
    this.isAsking = true;
    while (this.waiting) {
      const { target, edits } = this.waiting;
      const { round } = this;
      this.waiting = undefined;
      try {
        const command = { type: "edit_sketch", part: target.part, sketch: target.feature, edits } as const;
        const preview = await backend.change.preview(target.part, [command]);
        if (round === this.round) editor.set({ preview, failure: null, conflicts: [] });
      } catch (cause) {
        if (round === this.round) showFailure(target, toFailure(cause));
      }
    }
    this.isAsking = false;
  }
}
