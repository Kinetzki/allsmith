import type { AxisRef, BodyId, DisplayUnits, FeatureKind, ShapeKind, SketchPlane } from "../../../shared/contract";
import { hasGap } from "../../../shared/fields/gaps";
import { draftOfPlane } from "../../../shared/fields/PlaneField";
import { dot } from "../../../shared/geometry/vector";
import type { FeatureType } from "../../../shared/model/features";
import type { Option } from "../../../shared/ui";
import type { EndDraft } from "./ExtrudeFields";
import { FIRST_MOTIONS, goesOn, type MotionDraft } from "./MotionField";
import type { SecondRowDraft } from "./SecondRowField";

export type FieldSpec = { key: string; label: string } & (
  | { type: "step"; accepts: FeatureType[] }
  | { type: "steps"; accepts: FeatureType[] }
  | { type: "angle" | "count" | "flag" | "axis" | "plane" | "operation" | "text" | "round_face" }
  | { type: "length"; hint?: string }
  | { type: "optional_length"; question: string }
  | { type: "choice"; options: readonly Option<string>[] }
  | { type: "optional_text"; hint: string }
  | { type: "shapes"; accepts: ShapeKind }
  | { type: "body"; isOptional: boolean }
  | { type: "bodies" }
  | { type: "hole_depth" | "hole_style" }
  | { type: "extrude_end" | "second_size" }
  | { type: "repeated" | "motion" }
  | { type: "second_row"; initial: SecondRowDraft }
  | { type: "copies"; isMany: boolean }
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
  bodies: BodyId[];
}

interface FormDefinition {
  /** Where it depends on the others whether a field says anything, those that do. */
  fields: FieldSpec[] | ((draft: Draft) => FieldSpec[]);
  initial(context: FormContext): Draft;
  /** What a step can leave out, with what that means. */
  unsaid?: Draft;
}

export type FormType = Exclude<FeatureType, "sketch" | "imported">;

export const REPEATABLE: FeatureType[] = ["extrude", "revolve", "sweep", "loft", "hole", "text"];
const SKETCH: FeatureType[] = ["sketch"];

const lengthOf = (units: DisplayUnits, mm: number, inches: number) => (units === "inches" ? inches * 25.4 : mm);
const joinIfPossible = ({ bodies }: FormContext) =>
  bodies.length > 0 ? { type: "join", target: null } : { type: "new_body" };
const repeated = { type: "repeated", key: "source" } as const;
const sourcesIn = ({ source }: FormContext) => (source === undefined ? [] : [source]);
const operation = { type: "operation", key: "operation", label: "Result" } as const;

const ONE_WAY = [
  { value: "normal", label: "Along the normal" },
  { value: "reverse", label: "Against the normal" },
];
const BOTH_WAYS = [...ONE_WAY, { value: "symmetric", label: "Both sides" }];

const FLAT = 1e-6;

/** A model axis in the plane of the sketch. Around any other the sketch cannot be revolved. */
function axisWithin(plane: SketchPlane | undefined): AxisRef | undefined {
  if (!plane) return { type: "z" };
  if (Math.abs(dot(plane.origin, plane.normal)) > FLAT) return undefined;
  const [, y, z] = plane.normal.map((part) => Math.abs(part) < FLAT);
  return z ? { type: "z" } : y ? { type: "y" } : undefined;
}

/** At right angles to the first row, if that follows a model axis, and with the same spacing. */
const secondRow = (axis: unknown, spacing: unknown): SecondRowDraft => ({
  axis: { type: (axis as AxisRef | undefined)?.type === "y" ? "x" : "y" },
  spacing: (spacing as number | undefined) ?? Number.NaN,
  count: 2,
});

export const FORMS: Record<FormType, FormDefinition> = {
  extrude: {
    fields: ({ until, direction }) => {
      const end = until as EndDraft;
      const options = end?.type === "face" ? ONE_WAY : BOTH_WAYS;
      const fields: FieldSpec[] = [
        { type: "step", key: "sketch", label: "Sketch", accepts: SKETCH },
        { type: "extrude_end", key: "until", label: "Ends" },
      ];
      if (!end) fields.push({ type: "length", key: "distance", label: "Distance" });
      fields.push({ type: "choice", key: "direction", label: "Direction", options });
      if (!end && direction !== "symmetric") {
        fields.push({ type: "optional_length", key: "other_side", label: "Other side", question: "Also to the other side" });
      }
      return [...fields, operation];
    },
    unsaid: { distance: undefined, until: null, other_side: null },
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
      { type: "second_size", key: "second", label: "Second distance" },
    ],
    initial: ({ units }) => ({ edges: [], distance: lengthOf(units, 1, 0.0625) }),
    unsaid: { second: null },
  },
  shell: {
    fields: [
      { type: "shapes", key: "openings", label: "Open faces", accepts: "face" },
      { type: "length", key: "thickness", label: "Thickness" },
      { type: "flag", key: "outward", label: "Walls outward" },
    ],
    initial: ({ units }) => ({ openings: [], thickness: lengthOf(units, 2, 0.125) }),
    unsaid: { outward: false },
  },
  hole: {
    fields: [
      { type: "step", key: "sketch", label: "Points in", accepts: SKETCH },
      { type: "hole_style", key: "style", label: "Head" },
      { type: "length", key: "diameter", label: "Diameter" },
      { type: "hole_depth", key: "depth", label: "Depth" },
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
  text: {
    fields: [
      { type: "text", key: "text", label: "Text" },
      { type: "plane", key: "plane", label: "On" },
      operation,
      { type: "length", key: "height", label: "Height", hint: "That of a capital letter." },
      { type: "length", key: "depth", label: "Depth" },
      { type: "flag", key: "reverse", label: "To the other side" },
      { type: "length", key: "x", label: "Position X" },
      { type: "length", key: "y", label: "Position Y" },
      {
        type: "choice",
        key: "align",
        label: "Alignment",
        options: [
          { value: "left", label: "Begins there" },
          { value: "center", label: "Centered there" },
          { value: "right", label: "Ends there" },
        ],
      },
      { type: "angle", key: "angle", label: "Angle" },
    ],
    initial: ({ bodies, units }) => ({
      text: "",
      plane: bodies.length > 0 ? { type: "face", face: undefined, offset: 0 } : { type: "xy", offset: 0 },
      operation: bodies.length > 0 ? { type: "cut", target: null } : { type: "new_body" },
      height: lengthOf(units, 10, 0.5),
      depth: lengthOf(units, 0.5, 0.02),
      reverse: false,
      x: 0,
      y: 0,
      align: "center",
      angle: 0,
    }),
  },
  thread: {
    fields: [
      { type: "round_face", key: "face", label: "Round face" },
      {
        type: "length",
        key: "pitch",
        label: "Pitch",
        hint: "M3 has 0.5 mm, M4 0.7, M5 0.8, M6 1, M8 1.25 and M10 1.5.",
      },
      { type: "optional_length", key: "length", label: "Length", question: "Only a part of the face" },
      { type: "flag", key: "from_end", label: "Begins at the other end" },
      { type: "flag", key: "left_handed", label: "Left-handed" },
      {
        type: "length",
        key: "play",
        label: "Play",
        hint: "All around. For printed threads 0.1 to 0.2 mm are usual.",
      },
    ],
    initial: () => ({ face: undefined, pitch: 1, from_end: false, left_handed: false, play: 0 }),
    unsaid: { length: null },
  },
  linear_pattern: {
    fields: ({ axis, spacing }) => [
      { ...repeated, label: "Repeat" },
      { type: "axis", key: "axis", label: "Along" },
      { type: "length", key: "spacing", label: "Spacing" },
      { type: "count", key: "count", label: "Count" },
      { type: "second_row", key: "second", label: "Second direction", initial: secondRow(axis, spacing) },
    ],
    initial: (context) => ({
      source: sourcesIn(context),
      axis: { type: "x" },
      spacing: lengthOf(context.units, 20, 1),
      count: 3,
    }),
    unsaid: { second: null },
  },
  circular_pattern: {
    fields: [
      { ...repeated, label: "Repeat" },
      { type: "axis", key: "axis", label: "Around" },
      { type: "angle", key: "angle", label: "Total angle" },
      { type: "count", key: "count", label: "Count" },
    ],
    initial: (context) => ({ source: sourcesIn(context), axis: { type: "z" }, angle: 360, count: 4 }),
  },
  mirror: {
    fields: [
      { ...repeated, label: "Mirror" },
      { type: "plane", key: "plane", label: "Across" },
    ],
    initial: (context) => ({ source: sourcesIn(context), plane: { type: "yz", offset: 0 } }),
  },
  move_bodies: {
    fields: ({ motion }) => [
      { type: "bodies", key: "bodies", label: "Bodies" },
      { type: "motion", key: "motion", label: "Motion" },
      { type: "copies", key: "copies", label: "Copies", isMany: goesOn(motion as MotionDraft) },
    ],
    initial: ({ bodies }) => ({ bodies: bodies.length === 1 ? bodies : [], motion: FIRST_MOTIONS.move }),
    unsaid: { copies: null },
  },
  split_body: {
    fields: [
      { type: "body", key: "body", label: "Body", isOptional: false },
      { type: "plane", key: "plane", label: "Along" },
      {
        type: "choice",
        key: "keep",
        label: "Keep",
        options: [
          { value: "both", label: "Both halves" },
          { value: "front", label: "The half along the normal" },
          { value: "back", label: "The half against the normal" },
        ],
      },
    ],
    initial: ({ bodies: [body, ...others] }) => ({
      body: others.length === 0 ? body : undefined,
      plane: { type: "xy", offset: 0 },
      keep: "both",
    }),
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

export function fieldsOf(type: FormType, draft: Draft): FieldSpec[] {
  const { fields } = FORMS[type];
  return typeof fields === "function" ? fields(draft) : fields;
}

export const newDraft = (type: FormType, context: FormContext): Draft => ({
  ...FORMS[type].unsaid,
  ...FORMS[type].initial(context),
});

/** With a place for what the step leaves out, so that a formula finds it too. */
export function draftOf(type: FormType, kind: FeatureKind): Draft {
  const { type: _, ...parameters } = kind;
  const draft: Draft = { ...FORMS[type].unsaid, ...parameters };
  if ("source" in kind) draft.source = [kind.source].flat();
  if (kind.type === "mirror" || kind.type === "split_body" || kind.type === "text") draft.plane = draftOfPlane(kind.plane);
  if (kind.type === "move_bodies" && kind.motion.type === "mirror") {
    draft.motion = { ...kind.motion, plane: draftOfPlane(kind.motion.plane) };
  }
  if (kind.type === "extrude" && kind.until) {
    // Such a step says 0, which is no distance to begin with.
    draft.distance = kind.distance || undefined;
    if (kind.until.type === "face") draft.until = { offset: 0, ...kind.until };
  }
  return draft;
}

/** What is still missing in a field, or nothing when it is complete. */
export function gapIn(spec: FieldSpec, value: unknown): string | undefined {
  if (spec.type === "choice" && !spec.options.some((option) => option.value === value)) return "Choose one of these.";
  if (spec.type === "steps" && Array.isArray(value) && value.length < 2) return "Choose at least two sketches.";
  if (Array.isArray(value) && value.length === 0) {
    if (spec.type === "repeated") return "Choose a step.";
    return spec.type === "shapes" ? `Pick at least one ${spec.accepts}.` : "Choose at least one body.";
  }
  if (spec.type === "copies" && value === 0) return "Make at least one copy.";
  if (spec.type === "text" && String(value).trim() === "") return "Enter a text.";
  if (!hasGap(value)) return undefined;
  switch (spec.type) {
    case "step":
      return "Choose a step.";
    case "angle":
      return "Enter an angle.";
    case "copies":
    case "count":
      return "Enter a whole number.";
    case "axis":
      return "Choose an axis.";
    case "body":
      return "Choose a body.";
    case "round_face":
      return "Pick a round face.";
    case "hole_depth":
    case "hole_style":
    case "optional_length":
    case "length":
      return "Enter a length.";
    default:
      return "Fill this in.";
  }
}

/** Only for a draft without gaps. What a field has that is not shown says nothing, so it is left out. */
export function toKind(type: FormType, draft: Draft): FeatureKind {
  const { unsaid = {} } = FORMS[type];
  const shown = fieldsOf(type, draft).map(({ key }) => key);
  const isSaid = ([key, value]: [string, unknown]) => !(key in unsaid) || (shown.includes(key) && value !== unsaid[key]);
  const said = Object.fromEntries(Object.entries(draft).filter(isSaid));
  // The session writes a single step without a list too.
  if (Array.isArray(said.source) && said.source.length === 1) [said.source] = said.source;
  return { type, ...said } as FeatureKind;
}
