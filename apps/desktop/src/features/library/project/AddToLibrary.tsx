import { useState } from "react";

import type { LibraryRef, ProjectPart } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { type Failure, toFailure } from "../../../shared/ipc/failure";
import { Button, Dialog, ToolButton } from "../../../shared/ui";
import type { OnFailure } from "./corrections";

interface AddToLibraryProps {
  part: ProjectPart;
  /** Hears what everything that was added is called there. */
  onAdded(names: LibraryRef[]): void;
  onFailure: OnFailure;
}

/** Copies a part of the project into the user's own library. What is there already is replaced only when they agree. */
export function AddToLibrary({ part, onAdded, onFailure }: AddToLibraryProps) {
  const [isBusy, setBusy] = useState(false);
  const [taken, setTaken] = useState<string>();

  const add = async (replace: boolean) => {
    setTaken(undefined);
    setBusy(true);
    try {
      onAdded(await backend.library.add(part, replace));
    } catch (cause) {
      const failure = toFailure(cause);
      const known = takenName(failure);
      if (known && !replace) setTaken(known);
      else onFailure(failure);
    } finally {
      setBusy(false);
    }
  };

  const close = () => setTaken(undefined);
  return (
    <>
      <ToolButton icon="library" label="Add to own library" disabled={isBusy} onClick={() => void add(false)} />
      {taken && (
        <Dialog
          title="Replace the part in your library?"
          onCancel={close}
          actions={
            <>
              <Button variant="danger" onClick={() => void add(true)}>
                Replace
              </Button>
              <Button data-autofocus onClick={close}>
                Cancel
              </Button>
            </>
          }
        >
          <p>Your library already has a part {taken}. Replace it?</p>
        </Dialog>
      )}
    </>
  );
}

/** What is there already, when that is why the part was refused. */
function takenName({ code, details }: Failure): string | undefined {
  if (code !== "FILE_EXISTS" || typeof details !== "object" || details === null || !("id" in details)) return undefined;
  return typeof details.id === "string" ? details.id : undefined;
}
