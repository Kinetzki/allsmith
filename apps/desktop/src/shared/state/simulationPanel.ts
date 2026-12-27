import type { CircuitId, Place } from "../contract";
import { createDocumentMemory } from "./documentMemory";
import { createStore, useStore } from "./store";

const opened = createDocumentMemory<boolean>();

/** Whether the simulation of a circuit stands below its schematic. */
export const useIsSimulationOpen = (circuit: CircuitId): boolean => opened.useValue(circuit) ?? false;
/** The same for the active pane. */
export const isSimulationOpen = (circuit: CircuitId): boolean => opened.get(circuit) ?? false;
export const showSimulation = (circuit: CircuitId, isOpen: boolean) => opened.set(circuit, isOpen);

type PointListener = (place: Place) => void;

const listeners = new Set<PointListener>();

/** Tells which net or pin the user points out in the schematic while the simulation is open. */
export function onPointedOut(listener: PointListener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

interface PlaceRequest {
  owner: string;
  onPick: PointListener;
}

const asked = createStore<{ request: PlaceRequest | null }>({ request: null });

/** What is pointed out next goes to one field alone, until its request ends. The last one to ask gets it. */
export const requestPlace = (request: PlaceRequest) => asked.set({ request });

export function stopPlaceRequest(owner: string): void {
  if (asked.get().request?.owner === owner) asked.set({ request: null });
}

/** Whose request it is that a net or a pin is pointed out. */
export const usePlaceRequester = (): string | undefined => useStore(asked, ({ request }) => request?.owner);

export function pointOut(place: Place): void {
  const { request } = asked.get();
  for (const listener of request ? [request.onPick] : [...listeners]) listener(place);
}
