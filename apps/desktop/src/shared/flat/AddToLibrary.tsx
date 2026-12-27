import { type ReactNode, useState } from "react";

import type { ProjectPart } from "../contract";
import { type Failure, toFailure } from "../ipc/failure";
import { addToLibrary } from "../state/ownLibrary";
import { Button, Dialog } from "../ui";

interface AddToLibraryProps {
  part: ProjectPart;
  /** What is clicked for it. */
  button(props: { disabled: boolean; onClick(): void }): ReactNode;
  onFailure(failure: Failure): void;
}

/** Copies a part of the project into the user's own library. What is there already is replaced only when they agree. */
export function AddToLibrary({ part, button, onFailure }: AddToLibraryProps) {
  const [isBusy, setBusy] = useState(false);
  const [taken, setTaken] = useState<string>();

  const add = async (replace: boolean) => {
    setTaken(undefined);
    setBusy(true);
    try {
      await addToLibrary(part, replace);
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
      {button({ disabled: isBusy, onClick: () => void add(false) })}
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
