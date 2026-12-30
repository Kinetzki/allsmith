import type { ConstraintRule } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { distance2 } from "../../../shared/geometry/vector";
import {
  closestOnLine,
  type Figure,
  type LineShape,
  type PointShape,
  positiveAngle,
  type RoundShape,
  type SketchShape,
} from "./figure";

export type ConstraintTool =
  | "coincident"
  | "horizontal"
  | "vertical"
  | "parallel"
  | "perpendicular"
  | "tangent"
  | "equal"
  | "midpoint"
  | "symmetric"
  | "fixed";

export const CONSTRAINT_TOOLS: { tool: ConstraintTool; label: string; needs: string }[] = [
  { tool: "coincident", label: "Coincident", needs: "two points, or a point and a curve" },
  { tool: "horizontal", label: "Horizontal", needs: "lines" },
  { tool: "vertical", label: "Vertical", needs: "lines" },
  { tool: "parallel", label: "Parallel", needs: "two lines" },
  { tool: "perpendicular", label: "Perpendicular", needs: "two lines" },
  { tool: "tangent", label: "Tangent", needs: "a line and a round curve, or two round curves" },
  { tool: "equal", label: "Equal", needs: "two lines or two round curves" },
  { tool: "midpoint", label: "Midpoint", needs: "a point and a line" },
  { tool: "symmetric", label: "Symmetric", needs: "two points and a line" },
  { tool: "fixed", label: "Fixed", needs: "points" },
];

interface Sorted {
  points: PointShape[];
  lines: LineShape[];
  rounds: RoundShape[];
}

function sort(shapes: SketchShape[]): Sorted {
  return {
    points: shapes.filter((shape) => shape.type === "point"),
    lines: shapes.filter((shape) => shape.type === "line"),
    rounds: shapes.filter((shape): shape is RoundShape => shape.type === "arc" || shape.type === "circle"),
  };
}

/** The constraints a tool puts on the selected shapes. Empty when the selection does not fit. */
export function constraintsFor(tool: ConstraintTool, selected: SketchShape[]): ConstraintRule[] {
  const { points, lines, rounds } = sort(selected);
  const counts = `${points.length}p${lines.length}l${rounds.length}r`;
  const [p1, p2] = points;
  const [l1, l2] = lines;
  const [r1, r2] = rounds;
  switch (tool) {
    case "coincident":
      if (counts === "2p0l0r" && p1 && p2) return [{ type: "coincident", a: p1.id, b: p2.id }];
      if (points.length === 1 && lines.length + rounds.length === 1 && p1) {
        return [{ type: "point_on", point: p1.id, curve: (l1 ?? r1)?.id ?? "" }];
      }
      return [];
    case "horizontal":
    case "vertical":
      return points.length + rounds.length === 0 ? lines.map(({ id }) => ({ type: tool, line: id })) : [];
    case "parallel":
    case "perpendicular":
      return counts === "0p2l0r" && l1 && l2 ? [{ type: tool, a: l1.id, b: l2.id }] : [];
    case "tangent":
      if (counts === "0p1l1r" && l1 && r1) return [{ type: "tangent", a: l1.id, b: r1.id }];
      return counts === "0p0l2r" && r1 && r2 ? [{ type: "tangent", a: r1.id, b: r2.id }] : [];
    case "equal":
      if (counts === "0p2l0r" && l1 && l2) return [{ type: "equal", a: l1.id, b: l2.id }];
      return counts === "0p0l2r" && r1 && r2 ? [{ type: "equal", a: r1.id, b: r2.id }] : [];
    case "midpoint":
      return counts === "1p1l0r" && p1 && l1 ? [{ type: "midpoint", point: p1.id, line: l1.id }] : [];
    case "symmetric":
      return counts === "2p1l0r" && p1 && p2 && l1 ? [{ type: "symmetric", a: p1.id, b: p2.id, line: l1.id }] : [];
    case "fixed":
      return lines.length + rounds.length === 0 ? points.map(({ id, at }) => ({ type: "fixed", point: id, at })) : [];
  }
}

/** The dimension that measures the selection, with its present value. */
export function dimensionFor(selected: SketchShape[]): ConstraintRule | undefined {
  const { points, lines, rounds } = sort(selected);
  const [p1, p2] = points;
  const [l1, l2] = lines;
  const [r1] = rounds;
  switch (`${points.length}p${lines.length}l${rounds.length}r`) {
    case "0p1l0r":
      return l1 && { type: "distance", a: l1.start, b: l1.end, value: distance2(l1.from, l1.to) };
    case "2p0l0r":
      return p1 && p2 && { type: "distance", a: p1.id, b: p2.id, value: distance2(p1.at, p2.at) };
    case "1p1l0r":
      return p1 && l1 && pointToLine(p1.id, p1.at, l1);
    case "0p0l1r":
      return r1 && sizeOf(r1, r1.type === "circle" ? "diameter" : "radius");
    case "0p2l0r":
      return l1 && l2 && betweenLines(l1, l2);
    default:
      return undefined;
  }
}

const sizeOf = ({ id, radius }: RoundShape, type: "radius" | "diameter"): ConstraintRule => ({
  type,
  curve: id,
  value: type === "radius" ? radius : 2 * radius,
});

/** The ways to measure the same: across a round curve or from its centre, and between two points straight or along one axis. */
export function measuresLike(rule: ConstraintRule, { byId }: Figure): ConstraintRule[] {
  if (rule.type === "radius" || rule.type === "diameter") {
    const curve = byId.get(rule.curve);
    return curve?.type === "circle" || curve?.type === "arc" ? [sizeOf(curve, "diameter"), sizeOf(curve, "radius")] : [];
  }
  if (rule.type !== "distance" && rule.type !== "horizontal_distance" && rule.type !== "vertical_distance") return [];
  const [a, b] = [byId.get(rule.a), byId.get(rule.b)];
  if (a?.type !== "point" || b?.type !== "point") return [];
  const along = (type: "horizontal_distance" | "vertical_distance", axis: 0 | 1): ConstraintRule[] => {
    const value = b.at[axis] - a.at[axis];
    if (Math.abs(value) < 1e-6) return [];
    return [value > 0 ? { type, a: a.id, b: b.id, value } : { type, a: b.id, b: a.id, value: -value }];
  };
  return [
    { type: "distance", a: a.id, b: b.id, value: distance2(a.at, b.at) },
    ...along("horizontal_distance", 0),
    ...along("vertical_distance", 1),
  ];
}

const pointToLine = (a: string, at: LineShape["from"], line: LineShape): ConstraintRule => ({
  type: "distance",
  a,
  b: line.id,
  value: distance2(at, closestOnLine(at, line.from, line.to, true)),
});

/** An angle of at most 180 degrees, or the distance when the lines are parallel. */
function betweenLines(a: LineShape, b: LineShape): ConstraintRule {
  const direction = ({ from, to }: LineShape) => Math.atan2(to[1] - from[1], to[0] - from[0]);
  const degrees = (positiveAngle(direction(b) - direction(a)) * 180) / Math.PI;
  if (Math.min(degrees % 180, 180 - (degrees % 180)) < 0.01) return pointToLine(a.start, a.from, b);
  return degrees <= 180
    ? { type: "angle", a: a.id, b: b.id, degrees }
    : { type: "angle", a: b.id, b: a.id, degrees: 360 - degrees };
}

export const RULE_LABELS: Record<ConstraintRule["type"], { label: string; icon: IconName }> = {
  coincident: { label: "Coincident", icon: "coincident" },
  point_on: { label: "Point on curve", icon: "point_on" },
  horizontal: { label: "Horizontal", icon: "horizontal" },
  vertical: { label: "Vertical", icon: "vertical" },
  parallel: { label: "Parallel", icon: "parallel" },
  perpendicular: { label: "Perpendicular", icon: "perpendicular" },
  tangent: { label: "Tangent", icon: "tangent" },
  equal: { label: "Equal", icon: "equal" },
  distance: { label: "Distance", icon: "dimension" },
  horizontal_distance: { label: "Horizontal distance", icon: "dimension" },
  vertical_distance: { label: "Vertical distance", icon: "dimension" },
  radius: { label: "Radius", icon: "circle" },
  diameter: { label: "Diameter", icon: "diameter" },
  angle: { label: "Angle", icon: "angle" },
  midpoint: { label: "Midpoint", icon: "midpoint" },
  symmetric: { label: "Symmetric", icon: "symmetric" },
  fixed: { label: "Fixed", icon: "fixed" },
};

/** The number of a dimension. Other constraints have none. */
export function ruleValue(rule: ConstraintRule): { amount: number; isAngle: boolean } | undefined {
  if (rule.type === "angle") return { amount: rule.degrees, isAngle: true };
  return "value" in rule ? { amount: rule.value, isAngle: false } : undefined;
}

/** How the sketch shows a number, which has a sign in front while it follows a formula. */
export const followed = (number: string, formula: string | undefined): string =>
  formula === undefined ? number : `ƒ ${number}`;

export const withValue = (rule: ConstraintRule, amount: number): ConstraintRule =>
  rule.type === "angle" ? { ...rule, degrees: amount } : "value" in rule ? { ...rule, value: amount } : rule;

export function ruleEntities(rule: ConstraintRule): string[] {
  const { type: _, ...fields } = rule;
  return Object.values(fields).filter((value) => typeof value === "string");
}
