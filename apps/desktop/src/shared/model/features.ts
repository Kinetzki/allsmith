import type { FeatureKind } from "../contract";

export type FeatureType = FeatureKind["type"];

export const FEATURE_LABELS: Record<FeatureType, string> = {
  sketch: "Sketch",
  extrude: "Extrude",
  revolve: "Revolve",
  sweep: "Sweep",
  loft: "Loft",
  fillet: "Fillet",
  chamfer: "Chamfer",
  shell: "Shell",
  hole: "Hole",
  text: "Text",
  thread: "Thread",
  linear_pattern: "Linear pattern",
  circular_pattern: "Circular pattern",
  mirror: "Mirror",
  move_bodies: "Move bodies",
  split_body: "Split body",
  boolean: "Combine bodies",
  imported: "Import",
};

const SAY_WHAT_IS_DONE: FeatureType[] = ["move_bodies", "split_body", "boolean"];

/** The title of the form for a new step. */
export const titleOfNew = (type: FeatureType) =>
  SAY_WHAT_IS_DONE.includes(type) ? FEATURE_LABELS[type] : `Add ${FEATURE_LABELS[type].toLowerCase()}`;
