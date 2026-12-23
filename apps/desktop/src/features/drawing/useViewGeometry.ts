import { useEffect, useMemo, useState } from "react";

import type { Drawing, RenderedSheet, ViewId } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { useSession } from "../../shared/state/session";
import { useStore } from "../../shared/state/store";
import { loadTopology, topology } from "../../shared/state/topology";
import { axesOf, originOf } from "./model/axes";
import { shownParts, type ViewEdge, viewEdges } from "./model/edges";
import { subjectOf } from "./model/subjects";

export interface ViewGeometry {
  edges: ViewEdge[];
  /** Where the model's origin lies on the paper. */
  origin: Vec2;
}

/** The edges in every drawn view, so that they can be picked on the sheet. */
export function useViewGeometry(
  drawing: Drawing,
  sheet: RenderedSheet | undefined,
  isNeeded: boolean,
): { views: Map<ViewId, ViewGeometry>; failure: Failure | null } {
  const [failure, setFailure] = useState<Failure | null>(null);
  const snapshot = useSession((state) => state.snapshot);
  const loaded = useStore(topology, (state) => state.parts);

  const subjects = useMemo(() => {
    if (!isNeeded || !snapshot) return [];
    return drawing.views.flatMap(({ id }) => {
      const subject = subjectOf(drawing, id);
      if (!subject) return [];
      const { model, section } = subject;
      const state = model.type === "assembly" ? snapshot.assemblies[model.id] : undefined;
      return [{ id, section, parts: shownParts(model, snapshot.project, state) }];
    });
  }, [drawing, snapshot, isNeeded]);

  const wanted = [...new Set(subjects.flatMap(({ parts }) => parts.map(({ part }) => part)))].sort().join(" ");
  const revision = snapshot?.revision;
  useEffect(() => {
    if (!wanted) return;
    let isCurrent = true;
    Promise.all(wanted.split(" ").map(loadTopology)).then(
      () => isCurrent && setFailure(null),
      (cause: unknown) => isCurrent && setFailure(toFailure(cause)),
    );
    return () => {
      isCurrent = false;
    };
  }, [wanted, revision]);

  const views = useMemo(() => {
    const topologies = Object.fromEntries(Object.entries(loaded).map(([part, entry]) => [part, entry.topology]));
    const found = new Map<ViewId, ViewGeometry>();
    for (const { id, section, parts } of subjects) {
      const axes = axesOf(sheet, id);
      const origin = originOf(sheet, id);
      if (axes && origin) found.set(id, { edges: viewEdges({ axes, section, parts, topologies }), origin });
    }
    return found;
  }, [subjects, loaded, sheet]);

  return { views, failure };
}
