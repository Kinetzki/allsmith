import type { BodyId, BodyTopology, Member, PartId, ShownTopology } from "../contract";
import { backend } from "../ipc/backend";
import { memberId } from "../model/members";
import { session } from "./session";
import { createStore, useStore } from "./store";

interface TopologyState {
  /**
   * By the id of the part or board. Only what is current: one is missing while its topology is being read
   * again.
   */
  known: Record<string, ShownTopology>;
}

export const topology = createStore<TopologyState>({ known: {} });

export const topologyOf = (member: Member): ShownTopology | undefined => topology.get().known[memberId(member)];

export const usePartTopology = (part: PartId | undefined) =>
  useStore(topology, (state) => (part ? state.known[part]?.topology : undefined));

const wanted = new Map<string, number>();

/** Reads the topology of a part or of a board's plate again. The latest call for one wins. */
export async function loadTopology(of: Member): Promise<void> {
  const id = memberId(of);
  const ticket = (wanted.get(id) ?? 0) + 1;
  wanted.set(id, ticket);
  forget(id);
  const loaded = await backend.query.topology(of);
  if (wanted.get(id) === ticket) topology.set(({ known }) => ({ known: { ...known, [id]: loaded } }));
}

function forget(id: string): void {
  topology.set(({ known }) => {
    const { [id]: _, ...rest } = known;
    return { known: rest };
  });
}

export const isSameBody = (a: BodyId, b: BodyId) => a.feature === b.feature && a.index === b.index;

export const bodyTopology = (member: Member, body: BodyId): BodyTopology | undefined =>
  topologyOf(member)?.topology.bodies.find((candidate) => isSameBody(candidate.body, body));

let epoch = session.get().epoch;
session.subscribe(() => {
  const next = session.get();
  if (next.epoch === epoch && next.project) return;
  epoch = next.epoch;
  if (Object.keys(topology.get().known).length > 0) topology.set({ known: {} });
});
