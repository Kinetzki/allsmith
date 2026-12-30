import { useEffect, useMemo, useState } from "react";

import type { Drawing, RenderedSheet, ViewId } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { memberId } from "../../shared/model/members";
import { useSession } from "../../shared/state/session";
import { useStore } from "../../shared/state/store";
import { loadTopology, topology } from "../../shared/state/topology";
import { axesOf, originOf, placementsOf } from "./model/axes";
import { shownMembers, type ViewEdge, viewEdges } from "./model/edges";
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
): { views: Map<ViewId, ViewGeometry>; isLoading: boolean; failure: Failure | null } {
  const [failure, setFailure] = useState<Failure | null>(null);
  const snapshot = useSession((state) => state.snapshot);
  const loaded = useStore(topology, (state) => state.known);

  const subjects = useMemo(() => {
    if (!isNeeded || !snapshot) return [];
    return drawing.views.flatMap(({ id }) => {
      const subject = subjectOf(drawing, id);
      if (!subject) return [];
      const { model, section } = subject;
      return [{ id, section, members: shownMembers(model, snapshot.project, placementsOf(sheet, id)) }];
    });
  }, [drawing, snapshot, sheet, isNeeded]);

  const shown = new Map(subjects.flatMap(({ members }) => members.map(({ member }) => [memberId(member), member] as const)));
  const wanted = [...shown.keys()].sort().join(" ");
  const revision = snapshot?.revision;
  useEffect(() => {
    if (!wanted) return;
    let isCurrent = true;
    Promise.all([...shown.values()].map(loadTopology)).then(
      () => isCurrent && setFailure(null),
      (cause: unknown) => isCurrent && setFailure(toFailure(cause)),
    );
    return () => {
      isCurrent = false;
    };
  }, [wanted, revision]);

  const views = useMemo(() => {
    const topologies = Object.fromEntries(Object.entries(loaded).map(([id, entry]) => [id, entry.topology]));
    const found = new Map<ViewId, ViewGeometry>();
    for (const { id, section, members } of subjects) {
      const axes = axesOf(sheet, id);
      const origin = originOf(sheet, id);
      if (axes && origin) found.set(id, { edges: viewEdges({ axes, section, members, topologies }), origin });
    }
    return found;
  }, [subjects, loaded, sheet]);

  const isLoading = !failure && (!sheet || [...shown.keys()].some((id) => !(id in loaded)));
  return { views, isLoading, failure };
}
