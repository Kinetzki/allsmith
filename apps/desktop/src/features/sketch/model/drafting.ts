import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import {
  type Drawn,
  drawArc,
  drawCircle,
  type DrawingTool,
  drawLine,
  drawPoint,
  drawRectangle,
  isSamePlace,
  levelled,
  onRadius,
} from "./drawing";
import { type Figure, positiveAngle } from "./figure";
import { type Anchor, snappedTo } from "./snapping";

export interface Draft {
  /** What was clicked so far. */
  anchors: Anchor[];
  /** Radians the pointer went around the first anchor since the second, for arcs. */
  turned: number;
}

export const NO_DRAFT: Draft = { anchors: [], turned: 0 };

export const TOOL_HINTS: Record<DrawingTool, string[]> = {
  line: ["Click the start of the line.", "Click the end. Escape stops the chain."],
  rectangle: ["Click a corner.", "Click the opposite corner."],
  circle: ["Click the centre.", "Click a point on the circle."],
  arc: ["Click the centre of the arc.", "Click the start of the arc.", "Move around the centre and click the end."],
  point: ["Click where the point goes."],
};

/** Adds a click. Gives the finished shape once the tool has all it needs. */
export function click(tool: DrawingTool, draft: Draft, at: Anchor, construction: boolean): { draft: Draft; drawn?: Drawn } {
  const [first, second] = draft.anchors;
  const waitFor = (): { draft: Draft } => ({ draft: { anchors: [...draft.anchors, at], turned: 0 } });
  const finish = (drawn: Drawn | undefined) => (drawn ? { draft: NO_DRAFT, drawn } : { draft });
  switch (tool) {
    case "point":
      return finish(drawPoint(at, construction));
    case "line": {
      if (!first) return waitFor();
      const drawn = drawLine(first, at, construction);
      if (!drawn) return { draft };
      const isClosed = at.snap?.type === "point";
      return { draft: isClosed || !drawn.next ? NO_DRAFT : { anchors: [drawn.next], turned: 0 }, drawn };
    }
    case "rectangle":
      return first ? finish(drawRectangle(first, at, construction)) : waitFor();
    case "circle":
      return first ? finish(drawCircle(first, at, construction)) : waitFor();
    case "arc":
      if (first && !second && isSamePlace(first, at)) return { draft };
      if (!first || !second) return waitFor();
      return finish(drawArc(first, second, at, draft.turned, construction));
  }
}

/** Forgets the clicks from the first one on whose geometry is gone, for example after an undo. */
export function withoutLost(draft: Draft, { byId }: Figure): Draft {
  const lost = draft.anchors.findIndex(({ snap }) => {
    const id = snappedTo(snap);
    return id !== undefined && !byId.has(id);
  });
  return lost < 0 ? draft : { anchors: draft.anchors.slice(0, lost), turned: 0 };
}

/** Follows the pointer around an arc's centre. */
export function turn(draft: Draft, from: Vec2, to: Vec2): Draft {
  const [center, start] = draft.anchors;
  if (!center || !start) return draft;
  const angle = (at: Vec2) => Math.atan2(at[1] - center.at[1], at[0] - center.at[0]);
  const step = positiveAngle(angle(to) - angle(from) + Math.PI) - Math.PI;
  return { ...draft, turned: draft.turned + step };
}

/** The outline to show while a shape is being drawn. */
export function outline(tool: DrawingTool, { anchors, turned }: Draft, pointer: Anchor, perPixel: number): Vec2[] {
  const [first, second] = anchors;
  if (!first) return [];
  switch (tool) {
    case "point":
      return [];
    case "line":
      return [first.at, levelled(first.at, pointer).at];
    case "rectangle": {
      const [[left, bottom], [right, top]] = [first.at, pointer.at];
      return [first.at, [right, bottom], pointer.at, [left, top], first.at];
    }
    case "circle":
      return round(first.at, distance2(first.at, pointer.at), 0, 2 * Math.PI, perPixel);
    case "arc": {
      if (!second) return [first.at, pointer.at];
      const angle = (at: Vec2) => Math.atan2(at[1] - first.at[1], at[0] - first.at[0]);
      const end = onRadius(first.at, second.at, pointer.at).at;
      const forward = positiveAngle(angle(end) - angle(second.at));
      const sweep = turned < 0 ? forward - 2 * Math.PI : forward;
      return round(first.at, distance2(first.at, second.at), angle(second.at), sweep, perPixel);
    }
  }
}

/** How far the pieces of a round shape are from it at most, in pixels. */
const WITHIN = 0.1;
const MOST_PIECES = 720;

/** A round shape in as many pieces as it needs for its size on the screen. */
export function round([x, y]: Vec2, radius: number, start: number, sweep: number, perPixel: number): Vec2[] {
  const step = 2 * Math.acos(Math.max(0, 1 - (WITHIN * perPixel) / radius));
  const steps = Math.min(MOST_PIECES, Math.max(2, Math.ceil(Math.abs(sweep) / step)));
  return Array.from({ length: steps + 1 }, (_, index) => {
    const angle = start + (sweep * index) / steps;
    return [x + radius * Math.cos(angle), y + radius * Math.sin(angle)];
  });
}
