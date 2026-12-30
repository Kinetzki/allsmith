import type { FeatureId, InstanceId } from "../contract";
import { createDocumentMemory } from "./documentMemory";

const kept = createDocumentMemory<readonly string[]>();

const NOTHING: readonly string[] = [];

/** What pictures call the bodies of a part or board in an assembly starts like this. */
export const bodiesOfInstance = (instance: InstanceId): string => `${instance}/`;

/** What pictures call the bodies that a step of a part has made starts like this. */
export const bodiesOfStep = (feature: FeatureId): string => `${feature}:`;

export interface Hiding {
  /** What pictures call the hidden bodies starts like one of these. */
  hidden: readonly string[];
  hide(starts: readonly string[]): void;
  /** Shows also what was hidden on its own among these bodies. */
  show(start: string): void;
  /** Shows everything but these. */
  hideOnly(starts: readonly string[]): void;
}

/** What the pane around this, or the active one, does not show of a document in 3D. */
export function useHiding(document: string): Hiding {
  const hidden = kept.useValue(document) ?? NOTHING;
  const keep = kept.useSet();
  const without = (starts: readonly string[]) => hidden.filter((one) => !starts.some((start) => one.startsWith(start)));
  return {
    hidden,
    hide: (starts) => keep(document, [...without(starts), ...starts]),
    show: (start) => keep(document, without([start])),
    hideOnly: (starts) => keep(document, starts),
  };
}
