import type { ConstraintRule } from "../../../shared/contract";
import { middle2, type Vec2 } from "../../../shared/geometry/vector";
import { closestOnLine, type Figure, type SketchShape } from "./figure";

/** Where a dimension is drawn, in screen pixels. */
interface DimensionLayout {
  lines: [Vec2, Vec2][];
  label: Vec2;
}

const OFFSET = 26;
const OVERSHOOT = 4;
const ANGLE_RADIUS = 34;

type ToScreen = (at: Vec2) => Vec2 | undefined;

export function layoutDimension(rule: ConstraintRule, figure: Figure, toScreen: ToScreen, centre: Vec2): DimensionLayout | undefined {
  switch (rule.type) {
    case "distance":
    case "horizontal_distance":
    case "vertical_distance": {
      const ends = measuredEnds(figure.byId.get(rule.a), figure.byId.get(rule.b));
      const [a, b] = [ends && toScreen(ends[0]), ends && toScreen(ends[1])];
      if (!a || !b) return undefined;
      if (rule.type === "horizontal_distance") return level(a, b, centre, 0);
      if (rule.type === "vertical_distance") return level(a, b, centre, 1);
      return aligned(a, b, centre);
    }
    case "radius":
    case "diameter": {
      const curve = figure.byId.get(rule.curve);
      if (curve?.type !== "circle" && curve?.type !== "arc") return undefined;
      const angle = curve.type === "circle" ? Math.PI / 4 : curve.startAngle + curve.sweep / 2;
      const [cx, cy] = curve.middle;
      const [dx, dy] = [curve.radius * Math.cos(angle), curve.radius * Math.sin(angle)];
      const begin: Vec2 = rule.type === "radius" ? curve.middle : [cx - dx, cy - dy];
      const [from, to] = [toScreen(begin), toScreen([cx + dx, cy + dy])];
      if (!from || !to) return undefined;
      return { lines: [[from, extend(from, to, OFFSET)]], label: extend(from, to, OFFSET + 12) };
    }
    case "angle": {
      const [a, b] = [figure.byId.get(rule.a), figure.byId.get(rule.b)];
      if (a?.type !== "line" || b?.type !== "line") return undefined;
      const [a1, a2, b1, b2] = [toScreen(a.from), toScreen(a.to), toScreen(b.from), toScreen(b.to)];
      const corner = a1 && a2 && b1 && b2 && crossing(a1, a2, b1, b2);
      if (!corner) return undefined;
      const start = Math.atan2(a2[1] - a1[1], a2[0] - a1[0]);
      const middle = start - ((rule.degrees / 2) * Math.PI) / 180;
      const label: Vec2 = [corner[0] + ANGLE_RADIUS * Math.cos(middle), corner[1] + ANGLE_RADIUS * Math.sin(middle)];
      return { lines: [], label };
    }
    default:
      return undefined;
  }
}

/** Both points, or a point and its foot on a line. */
function measuredEnds(a: SketchShape | undefined, b: SketchShape | undefined): [Vec2, Vec2] | undefined {
  if (a?.type === "point" && b?.type === "point") return [a.at, b.at];
  if (a?.type === "point" && b?.type === "line") return [a.at, closestOnLine(a.at, b.from, b.to, true)];
  if (a?.type === "line" && b?.type === "point") return [closestOnLine(b.at, a.from, a.to, true), b.at];
  return undefined;
}

/** Parallel to the measured distance, on the side away from the middle of the sketch. */
function aligned(a: Vec2, b: Vec2, centre: Vec2): DimensionLayout {
  const length = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
  const normal: Vec2 = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
  const middle = middle2(a, b);
  const isInward = normal[0] * (middle[0] - centre[0]) + normal[1] * (middle[1] - centre[1]) < 0;
  const out: Vec2 = isInward ? [-normal[0], -normal[1]] : normal;
  const move = ([x, y]: Vec2, by: number): Vec2 => [x + out[0] * by, y + out[1] * by];
  return {
    lines: [
      [move(a, OFFSET), move(b, OFFSET)],
      [move(a, OVERSHOOT), move(a, OFFSET + OVERSHOOT)],
      [move(b, OVERSHOOT), move(b, OFFSET + OVERSHOOT)],
    ],
    label: move(middle, OFFSET),
  };
}

/** Along one screen axis, beyond the outer of the two points. */
function level(a: Vec2, b: Vec2, centre: Vec2, axis: 0 | 1): DimensionLayout {
  const across = axis === 0 ? 1 : 0;
  const isBeyond = (a[across] + b[across]) / 2 >= centre[across];
  const at = isBeyond ? Math.max(a[across], b[across]) + OFFSET : Math.min(a[across], b[across]) - OFFSET;
  const drop = ([x, y]: Vec2): Vec2 => (axis === 0 ? [x, at] : [at, y]);
  return {
    lines: [
      [drop(a), drop(b)],
      [a, drop(a)],
      [b, drop(b)],
    ],
    label: middle2(drop(a), drop(b)),
  };
}

function extend(from: Vec2, to: Vec2, by: number): Vec2 {
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]) || 1;
  return [to[0] + ((to[0] - from[0]) / length) * by, to[1] + ((to[1] - from[1]) / length) * by];
}

function crossing(a1: Vec2, a2: Vec2, b1: Vec2, b2: Vec2): Vec2 | undefined {
  const [ax, ay, bx, by] = [a2[0] - a1[0], a2[1] - a1[1], b2[0] - b1[0], b2[1] - b1[1]];
  const determinant = ax * by - ay * bx;
  if (Math.abs(determinant) < 1e-9) return undefined;
  const t = ((b1[0] - a1[0]) * by - (b1[1] - a1[1]) * bx) / determinant;
  return [a1[0] + t * ax, a1[1] + t * ay];
}
