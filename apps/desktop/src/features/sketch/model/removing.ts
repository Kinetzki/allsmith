import type { EntityId, SketchEdit, SketchEntity, SketchGeometry } from "../../../shared/contract";

function pointsOf(geometry: SketchGeometry): EntityId[] {
  switch (geometry.type) {
    case "point":
      return [];
    case "line":
      return [geometry.start, geometry.end];
    case "circle":
      return [geometry.center];
    case "arc":
      return [geometry.center, geometry.start, geometry.end];
  }
}

/**
 * Removes the chosen entities, the curves that need a chosen point, and the points that only a
 * removed curve used. Left alone, those would become places to drill.
 */
export function removeEntities(entities: SketchEntity[], chosen: ReadonlySet<EntityId>): SketchEdit[] {
  const curves = entities.filter(
    ({ id, geometry }) => geometry.type !== "point" && [id, ...pointsOf(geometry)].some((one) => chosen.has(one)),
  );
  const removed = new Set(curves);
  const kept = new Set(entities.filter((entity) => !removed.has(entity)).flatMap(({ geometry }) => pointsOf(geometry)));
  const orphaned = new Set(curves.flatMap(({ geometry }) => pointsOf(geometry)).filter((point) => !kept.has(point)));
  const points = entities.filter(
    ({ id, geometry }) => geometry.type === "point" && (chosen.has(id) || orphaned.has(id)),
  );
  return [...curves, ...points].map(({ id }) => ({ type: "remove_entity", entity: id }));
}
