import { useMemo } from "react";

import type { FeatureStatus, PartId, ShapeRef } from "../contract";
import { usePartTopology } from "../state/topology";

export type IsLost = (shape: ShapeRef) => boolean;

const keyOf = ({ kind, name }: ShapeRef) => `${kind} ${name}`;

/**
 * Tells which faces and edges a step has lost. Undefined while the topology is being read again, and
 * for a step that did not fail for this reason: one that works uses up its own edges.
 */
export function useLostShapes(part: PartId, status: FeatureStatus | undefined): IsLost | undefined {
  const topology = usePartTopology(part);
  const hasLost = status?.type === "failed" && status.code === "REF_LOST";
  return useMemo(() => {
    if (!hasLost || !topology) return undefined;
    const shapes = topology.bodies.flatMap(({ faces, edges }) => [...faces, ...edges]);
    const present = new Set(shapes.map(({ reference }) => keyOf(reference)));
    return (shape) => !present.has(keyOf(shape));
  }, [hasLost, topology]);
}
