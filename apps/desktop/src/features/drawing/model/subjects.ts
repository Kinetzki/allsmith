import type { Drawing, ModelRef, ViewId } from "../../../shared/contract";
import type { Vec3 } from "../../../shared/geometry/vector";

export interface CutPlane {
  origin: Vec3;
  /** Points to the side that is cut away. */
  normal: Vec3;
}

/** What a view shows of the project. */
interface Subject {
  model: ModelRef;
  section: CutPlane | undefined;
}

/** Follows a view's parents up to its base view. Undefined when the chain is broken. */
export function subjectOf(drawing: Drawing, id: ViewId, seen: ViewId[] = []): Subject | undefined {
  const kind = drawing.views.find((view) => view.id === id)?.kind;
  if (!kind || seen.includes(id)) return undefined;
  if (kind.type === "base") return { model: kind.model, section: undefined };
  const parent = subjectOf(drawing, kind.parent, [...seen, id]);
  if (!parent) return undefined;
  return { model: parent.model, section: kind.type === "section" ? { origin: kind.origin, normal: kind.normal } : undefined };
}

export const showsAssembly = (drawing: Drawing, id: ViewId): boolean => subjectOf(drawing, id)?.model.type === "assembly";
