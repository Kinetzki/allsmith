import type { AddedParts, ProjectPart } from "../contract";
import { backend } from "../ipc/backend";

type AddedListener = (added: AddedParts) => void;

const listeners = new Set<AddedListener>();

/** Tells what has gone into the user's own library. */
export function onAddedToLibrary(listener: AddedListener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Copies a part of the project into the user's own library. */
export async function addToLibrary(part: ProjectPart, replace: boolean): Promise<void> {
  const added = await backend.library.add(part, replace);
  for (const listener of listeners) listener(added);
}
