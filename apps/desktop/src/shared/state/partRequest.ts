import type { LibraryItem, LibraryRef, PartKind } from "../contract";
import { createStore, useStore } from "./store";

/** A symbol or footprint that the user took from the library. */
export interface ChosenPart {
  name: LibraryRef;
  item: LibraryItem;
}

export interface PartRequest {
  /** Another one for each request, so that nothing of the last one is left in the window. */
  id: number;
  kind: PartKind;
  /** What is searched for at first. */
  text: string;
  answer(chosen: ChosenPart | undefined): void;
}

const requested = createStore<{ request: PartRequest | undefined }>({ request: undefined });
let count = 0;

export const usePartRequest = () => useStore(requested, ({ request }) => request);

/** Closes the library window without a choice. */
export const dropPartRequest = () => requested.get().request?.answer(undefined);

/** Opens the library window. Resolves to nothing when the user closes it without a choice. */
export function askForPart(kind: PartKind, text = ""): Promise<ChosenPart | undefined> {
  dropPartRequest();
  return new Promise((resolve) => {
    const answer = (chosen: ChosenPart | undefined) => {
      requested.set({ request: undefined });
      resolve(chosen);
    };
    count += 1;
    requested.set({ request: { id: count, kind, text, answer } });
  });
}
