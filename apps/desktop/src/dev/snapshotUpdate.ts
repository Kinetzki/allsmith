import type { Snapshot, SnapshotUpdate } from "../shared/contract";

const ids = (list: { id: string }[]) => list.map(({ id }) => id);

/** The answer to a window that has nothing yet. */
export function completeUpdate(snapshot: Snapshot): SnapshotUpdate {
  const { parts, assemblies, drawings, circuits, boards, symbols, footprints, simulation_models } = snapshot.project;
  return {
    snapshot,
    documents: {
      parts: ids(parts),
      assemblies: ids(assemblies),
      drawings: ids(drawings),
      circuits: ids(circuits),
      boards: ids(boards),
      symbols: ids(symbols),
      footprints: ids(footprints),
      simulation_models: ids(simulation_models),
    },
  };
}
