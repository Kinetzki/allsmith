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
  linear_pattern: "Linear pattern",
  circular_pattern: "Circular pattern",
  mirror: "Mirror",
  boolean: "Combine bodies",
  imported: "Import",
};
