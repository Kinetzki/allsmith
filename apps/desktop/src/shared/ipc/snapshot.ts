import type { Snapshot, SnapshotUpdate } from "../contract";

type Entry<T> = [id: string, value: T];

/** In the order of `ids`, each from the answer or else as the window has it. */
function complete<T>(ids: string[], sent: Entry<T>[], known: Entry<T>[]): Entry<T>[] {
  const found = new Map([...known, ...sent]);
  return ids.map((id) => {
    const value = found.get(id);
    if (value === undefined) throw new Error("The app left out a document that the window does not have.");
    return [id, value];
  });
}

const documents = <T extends { id: string }>(ids: string[], sent: T[], known: T[] = []): T[] => {
  const byId = (list: T[]) => list.map((each): Entry<T> => [each.id, each]);
  return complete(ids, byId(sent), byId(known)).map(([, value]) => value);
};

const states = <T>(ids: string[], sent: Record<string, T>, known: Record<string, T> = {}): Record<string, T> =>
  Object.fromEntries(complete(ids, Object.entries(sent), Object.entries(known)));

/** The snapshot that an answer describes together with the one that the window has. */
export function toSnapshot({ snapshot, documents: ids }: SnapshotUpdate, known: Snapshot | null): Snapshot {
  const { project } = snapshot;
  const before = known?.project;
  return {
    ...snapshot,
    project: {
      ...project,
      parts: documents(ids.parts, project.parts, before?.parts),
      assemblies: documents(ids.assemblies, project.assemblies, before?.assemblies),
      drawings: documents(ids.drawings, project.drawings, before?.drawings),
      circuits: documents(ids.circuits, project.circuits, before?.circuits),
      boards: documents(ids.boards, project.boards, before?.boards),
      symbols: documents(ids.symbols, project.symbols, before?.symbols),
      footprints: documents(ids.footprints, project.footprints, before?.footprints),
      simulation_models: documents(ids.simulation_models, project.simulation_models, before?.simulation_models),
    },
    parts: states(ids.parts, snapshot.parts, known?.parts),
    assemblies: states(ids.assemblies, snapshot.assemblies, known?.assemblies),
  };
}
