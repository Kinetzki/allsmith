import type { BodyId, BodyTopology, PartId, PartTopology } from "../contract";
import { backend } from "../ipc/backend";
import { session } from "./session";
import { createStore, useStore } from "./store";

interface TopologyState {
  /** Only what is current. A part is missing while its topology is being read again. */
  parts: Record<PartId, PartTopology>;
}

export const topology = createStore<TopologyState>({ parts: {} });

export const usePartTopology = (part: PartId | undefined) =>
  useStore(topology, (state) => (part ? state.parts[part]?.topology : undefined));

const wanted = new Map<PartId, number>();

/** Reads the topology of a part again. The latest call for a part wins. */
export async function loadTopology(part: PartId): Promise<void> {
  const ticket = (wanted.get(part) ?? 0) + 1;
  wanted.set(part, ticket);
  forget(part);
  const loaded = await backend.query.topology(part);
  if (wanted.get(part) === ticket) topology.set(({ parts }) => ({ parts: { ...parts, [part]: loaded } }));
}

function forget(part: PartId): void {
  topology.set(({ parts }) => {
    const { [part]: _, ...rest } = parts;
    return { parts: rest };
  });
}

export const isSameBody = (a: BodyId, b: BodyId) => a.feature === b.feature && a.index === b.index;

export const bodyTopology = (part: PartId, body: BodyId): BodyTopology | undefined =>
  topology.get().parts[part]?.topology.bodies.find((candidate) => isSameBody(candidate.body, body));

let epoch = session.get().epoch;
session.subscribe(() => {
  const next = session.get();
  if (next.epoch === epoch && next.project) return;
  epoch = next.epoch;
  if (Object.keys(topology.get().parts).length > 0) topology.set({ parts: {} });
});
