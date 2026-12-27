import type {
  ComponentSimulation,
  DataSheetKind,
  ModelSource,
  PickedModels,
  UnmatchedPins,
} from "../../../shared/contract";
import type { StatedPins } from "../../../shared/ipc/backend";
import type { Failure } from "../../../shared/ipc/failure";

/** The pins of a simulation model that nobody can match by their names. */
export interface PinsQuestion {
  type: "pins";
  source: ModelSource;
  unmatched: UnmatchedPins;
}

/** What has to be said before a component can have a simulation model. */
export type Question =
  | { type: "data_sheet"; kinds: DataSheetKind[] }
  | { type: "file"; picked: PickedModels }
  | PinsQuestion;

/** Nothing when the simulation model was refused for another reason. */
export const pinsQuestion = (source: ModelSource, failure: Failure): PinsQuestion | undefined =>
  isAboutPins(failure) ? { type: "pins", source, unmatched: failure.details } : undefined;

const isAboutPins = (failure: Failure): failure is Failure & { details: UnmatchedPins } =>
  failure.code === "PINS_UNMATCHED";

/** The pins as the component has them now, for a model with the same ones. */
export const pinsNow = (simulation: ComponentSimulation | null, pins: string[]): StatedPins[] | null =>
  simulation?.type === "model"
    ? simulation.copies.map((copy) => Object.fromEntries(pins.map((pin) => [pin, copy[pin] ?? null])))
    : null;
