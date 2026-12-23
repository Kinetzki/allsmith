import type { AxisRef, DisplayUnits, FeatureKind, ShapeKind, SketchPlane } from "../../../shared/contract";
import { dot } from "../../../shared/geometry/vector";
import type { FeatureType } from "../../../shared/model/features";
import type { Option } from "../../../shared/ui";

export type FieldSpec = { key: string; label: string } & (
  | { type: "step"; accepts: FeatureType[] }
  | { type: "steps"; accepts: FeatureType[] }
  | { type: "length" | "angle" | "count" | "flag" | "axis" | "plane" | "operation" }
  | { type: "choice"; options: readonly Option<string>[] }
  | { type: "optional_text"; hint: string }
  | { type: "shapes"; accepts: ShapeKind }
  | { type: "body"; isOptional: boolean }
  | { type: "bodies" }
  | { type: "hole_depth" | "hole_style" }
);

/** The parameters while they are being entered. Unreadable numbers are `undefined` or NaN. */
export type Draft = Record<string, unknown>;

export interface FormContext {
  units: DisplayUnits;
  /** The sketch to start from: the chosen one, the selected one, or else the latest. */
  sketch: string | undefined;
  /** Where that sketch lies, once it is built. */
  plane: SketchPlane | undefined;
  /** The step to repeat: the selected one, or else the latest that can be repeated. */
  source: string | undefined;
  hasBodies: boolean;
}

interface FormDefinition {
  fields: FieldSpec[];
  initial(context: FormContext): Draft;
}

export type FormType = Exclude<FeatureType, "sketch" | "imported">;

export const REPEATABLE: FeatureType[] = ["extrude", "revolve", "sweep", "loft", "hole"];
const SKETCH: FeatureType[] = ["sketch"];

const lengthOf = (units: DisplayUnits, mm: number, inches: number) => (units === "inches" ? inches * 25.4 : mm);
const joinIfPossible = ({ hasBodies }: FormContext) =>
  hasBodies ? { type: "join", target: null } : { type: "new_body" };
const operation = { type: "operation", key: "operation", label: "Result" } as const;

const FLAT = 1e-6;

/** A model axis in the plane of the sketch. Around any other the sketch cannot be revolved. */
function axisWithin(plane: SketchPlane | undefined): AxisRef | undefined {
  if (!plane) return { type: "z" };
  if (Math.abs(dot(plane.origin, plane.normal)) > FLAT) return undefined;
  const [, y, z] = plane.normal.map((part) => Math.abs(part) < FLAT);
  return z ? { type: "z" } : y ? { type: "y" } : undefined;
}

export const FORMS: Record<FormType, FormDefinition> = {
  extrude: {
    fields: [
      { type: "step", key: "sketch", label: "Sketch", accepts: SKETCH },
      { type: "length", key: "distance", label: "Distance" },
      {
        type: "choice",
        key: "direction",
        label: "Direction",
        options: [
          { value: "normal", label: "Along the normal" },
          { value: "reverse", label: "Against the normal" },
          { value: "symmetric", label: "Both sides" },
        ],
      },
      operation,
    ],
    initial: (context) => ({
      sketch: context.sketch,
      distance: lengthOf(context.units, 10, 0.5),
      direction: "normal",
      operation: joinIfPossible(context),
    }),
  },
  revolve: {
    fields: [
      { type: "step", key: "sketch", label: "Sketch", accepts: SKETCH },
      { type: "axis", key: "axis", label: "Axis" },
      { type: "angle", key: "angle", label: "Angle" },
      operation,
    ],
    initial: (context) => ({
      sketch: context.sketch,
      axis: axisWithin(context.plane),
      angle: 360,
      operation: joinIfPossible(context),
    }),
  },
  sweep: {
    fields: [
      { type: "step", key: "profile", label: "Profile", accepts: SKETCH },
      { type: "step", key: "path", label: "Path", accepts: SKETCH },
      operation,
    ],
    initial: (context) => ({ profile: undefined, path: context.sketch, operation: joinIfPossible(context) }),
  },
  loft: {
    fields: [
      { type: "steps", key: "profiles", label: "Profiles", accepts: SKETCH },
      { type: "flag", key: "ruled", label: "Straight sides" },
      operation,
    ],
    initial: (context) => ({ profiles: [], ruled: false, operation: joinIfPossible(context) }),
  },
  fillet: {
    fields: [
      { type: "shapes", key: "edges", label: "Edges", accepts: "edge" },
      { type: "length", key: "radius", label: "Radius" },
    ],
    initial: ({ units }) => ({ edges: [], radius: lengthOf(units, 1, 0.0625) }),
  },
  chamfer: {
    fields: [
      { type: "shapes", key: "edges", label: "Edges", accepts: "edge" },
      { type: "length", key: "distance", label: "Distance" },
    ],
    initial: ({ units }) => ({ edges: [], distance: lengthOf(units, 1, 0.0625) }),
  },
  shell: {
    fields: [
      { type: "shapes", key: "openings", label: "Open faces", accepts: "face" },
      { type: "length", key: "thickness", label: "Thickness" },
    ],
    initial: ({ units }) => ({ openings: [], thickness: lengthOf(units, 2, 0.125) }),
  },
  hole: {
    fields: [
      { type: "step", key: "sketch", label: "Points in", accepts: SKETCH },
      { type: "length", key: "diameter", label: "Diameter" },
      { type: "hole_depth", key: "depth", label: "Depth" },
      { type: "hole_style", key: "style", label: "Head" },
      { type: "optional_text", key: "thread", label: "Thread", hint: "A note such as M6x1. No thread is modelled." },
      { type: "body", key: "target", label: "Body", isOptional: true },
    ],
    initial: ({ sketch, units }) => ({
      sketch,
      diameter: lengthOf(units, 5, 0.25),
      depth: { type: "through" },
      style: { type: "simple" },
      thread: null,
      target: null,
    }),
  },
  linear_pattern: {
    fields: [
      { type: "step", key: "source", label: "Repeat", accepts: REPEATABLE },
      { type: "axis", key: "axis", label: "Along" },
      { type: "length", key: "spacing", label: "Spacing" },
      { type: "count", key: "count", label: "Count" },
    ],
    initial: ({ source, units }) => ({ source, axis: { type: "x" }, spacing: lengthOf(units, 20, 1), count: 3 }),
  },
  circular_pattern: {
    fields: [
      { type: "step", key: "source", label: "Repeat", accepts: REPEATABLE },
      { type: "axis", key: "axis", label: "Around" },
      { type: "angle", key: "angle", label: "Total angle" },
      { type: "count", key: "count", label: "Count" },
    ],
    initial: ({ source }) => ({ source, axis: { type: "z" }, angle: 360, count: 4 }),
  },
  mirror: {
    fields: [
      { type: "step", key: "source", label: "Mirror", accepts: REPEATABLE },
      { type: "plane", key: "plane", label: "Across" },
    ],
    initial: ({ source }) => ({ source, plane: { type: "yz", offset: 0 } }),
  },
  boolean: {
    fields: [
      { type: "body", key: "target", label: "Body", isOptional: false },
      { type: "bodies", key: "tools", label: "With" },
      {
        type: "choice",
        key: "operation",
        label: "Result",
        options: [
          { value: "union", label: "Join them" },
          { value: "cut", label: "Cut from the body" },
          { value: "intersect", label: "Keep what they share" },
        ],
      },
    ],
    initial: () => ({ target: undefined, tools: [], operation: "union" }),
  },
};

export const hasForm = (type: FeatureType): type is FormType => type in FORMS;

export function draftOf(kind: FeatureKind): Draft {
  const { type: _, ...parameters } = kind;
  return parameters;
}

/** What is still missing in a field, or nothing when it is complete. */
export function gapIn(spec: FieldSpec, value: unknown): string | undefined {
  if (spec.type === "steps" && Array.isArray(value) && value.length < 2) return "Choose at least two sketches.";
  if (Array.isArray(value) && value.length === 0) {
    return spec.type === "shapes" ? `Pick at least one ${spec.accepts}.` : "Choose at least one body.";
  }
  if (!hasGap(value)) return undefined;
  switch (spec.type) {
    case "step":
      return "Choose a step.";
    case "angle":
      return "Enter an angle.";
    case "count":
      return "Enter a whole number.";
    case "axis":
      return "Choose an axis.";
    case "plane":
      return "Choose a plane.";
    case "body":
      return "Choose a body.";
    case "hole_depth":
    case "hole_style":
    case "length":
      return "Enter a length.";
    default:
      return "Fill this in.";
  }
}

function hasGap(value: unknown): boolean {
  if (value === undefined || Number.isNaN(value)) return true;
  return typeof value === "object" && value !== null && Object.values(value).some(hasGap);
}

/** Only for a draft without gaps. */
export const toKind = (type: FormType, draft: Draft): FeatureKind => ({ type, ...draft }) as FeatureKind;
