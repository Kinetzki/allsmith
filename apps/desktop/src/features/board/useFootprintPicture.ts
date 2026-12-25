import { useEffect } from "react";

import type { LibraryRef } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { titleOf } from "../../shared/model/libraryNames";
import { useReply } from "../../shared/state/useReply";
import { editor } from "./editor";

/** What the footprint in the user's hand looks like, with its place at (0, 0). Nothing until the app has drawn it. */
export function useFootprintPicture(name: LibraryRef | undefined): Uint8Array | undefined {
  const reply = useReply(name, (wanted) => backend.library.scene("footprint", wanted, 1, 0, false));
  const isMeant = reply !== undefined && reply.question === name;
  const failure = isMeant ? reply.failure : undefined;
  useEffect(() => {
    if (name && failure) editor.set({ note: `There is no picture of ${titleOf(name)}. ${failure.message}` });
  }, [failure]);
  return isMeant ? reply.value : undefined;
}
