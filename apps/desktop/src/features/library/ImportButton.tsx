import { useState } from "react";

import type { ImportedParts, LeftOut } from "../../shared/contract";
import { type Failure, toFailure } from "../../shared/ipc/failure";
import { importParts } from "../../shared/state/session";
import { Button } from "../../shared/ui";

interface ImportButtonProps {
  onImported(parts: ImportedParts): void;
  /** Hears what the project cannot have of the file. */
  onLeftOut(leftOut: LeftOut[]): void;
  /** Nothing when it is tried anew. */
  onFailure(failure: Failure | undefined): void;
}

/** Takes symbols or a footprint from a file of KiCad into the project, where the search finds them. */
export function ImportButton({ onImported, onLeftOut, onFailure }: ImportButtonProps) {
  const [isBusy, setBusy] = useState(false);
  const choose = async () => {
    setBusy(true);
    onFailure(undefined);
    try {
      const imported = await importParts();
      if (!imported) return;
      onImported(imported);
      if (imported.left_out.length > 0) onLeftOut(imported.left_out);
    } catch (cause) {
      onFailure(toFailure(cause));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Button className="lb-import" disabled={isBusy} onClick={() => void choose()}>
      Import from KiCad file…
    </Button>
  );
}
