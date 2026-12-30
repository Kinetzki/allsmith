import { useMemo } from "react";

import type { EntityId, Feature, FeatureStatus, Sketch, SketchPlane } from "../../shared/contract";
import { type Focus, planePoint, type PlaneFrame } from "../../shared/geometry/camera";
import { frameOf } from "../../shared/geometry/planes";
import { session, useSession } from "../../shared/state/session";
import { type SketchRef, useEditor } from "./editor";
import { buildFigure, type Figure } from "./model/figure";

export interface OpenSketch extends SketchRef {
  name: string;
  sketch: Sketch;
  formulas: Feature["formulas"];
  status: FeatureStatus | undefined;
  /** Curves whose edges of the body are gone. */
  strays: EntityId[];
  figure: Figure;
}

/** The sketch as the session reports it, or as the solver previews it during a drag. */
export function useSketch({ part, feature }: SketchRef): OpenSketch | undefined {
  const step = useSession((state) =>
    state.snapshot?.project.parts.find(({ id }) => id === part)?.features.find(({ id }) => id === feature),
  );
  const solved = useSession((state) => state.snapshot?.parts[part]);
  const preview = useEditor((state) => state.preview);
  return useMemo(() => {
    if (step?.kind.type !== "sketch") return undefined;
    const { sketch } = step.kind;
    // A preview says where things are. What can still move stays what the session reported.
    const figure = buildFigure(sketch, preview && solved ? { ...preview, features: solved.features } : solved, feature);
    const { name, formulas } = step;
    const [status, strays] = [solved?.features[feature], solved?.strays[feature] ?? []];
    return { part, feature, name, sketch, formulas, status, strays, figure };
  }, [step, solved, preview, part, feature]);
}

/** Whether there can be edges for the sketch to take. */
export const useHasBody = ({ part, feature }: SketchRef): boolean =>
  useSession(({ snapshot }) => {
    const steps = snapshot?.project.parts.find(({ id }) => id === part)?.features ?? [];
    const own = steps.findIndex(({ id }) => id === feature);
    return steps.slice(0, Math.max(0, own)).some(({ kind }) => kind.type !== "sketch");
  });

/**
 * Where the sketch lies. Undefined when it could not be built, such as after its face was lost.
 * The object stays the same while its numbers do, so the camera is left alone.
 */
export function useSketchPlane(ref: SketchRef | undefined): PlaneFrame | undefined {
  const key = useSession(({ snapshot }) => ref && JSON.stringify(snapshot?.parts[ref.part]?.sketch_planes[ref.feature]));
  return useMemo(() => (key ? frameOf(JSON.parse(key) as SketchPlane) : undefined), [key]);
}

/** Where the camera should look when a sketch is opened. It stays the same while geometry changes. */
export function useSketchFocus(ref: SketchRef | undefined, plane: PlaneFrame | undefined): Focus | undefined {
  const part = ref?.part;
  const feature = ref?.feature;
  return useMemo(() => {
    if (!part || !feature || !plane) return undefined;
    const state = session.get().snapshot?.parts[part];
    const points = state?.sketch_points[feature] ?? {};
    const reach = Math.max(0, ...Object.values(state?.sketch_radii[feature] ?? {}));
    const around = Object.values(points).flatMap(([x, y]) => [
      planePoint(plane, [x - reach, y - reach]),
      planePoint(plane, [x + reach, y + reach]),
    ]);
    return { plane, around };
  }, [part, feature, plane]);
}
