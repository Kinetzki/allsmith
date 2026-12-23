import { Button, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { reloadProject } from "../projects";
import { closeQuestion } from "../shell";
import { ChangedFiles } from "./ChangedFiles";

export function ExternalChangeDialog({ files }: { files: string[] }) {
  const { busy, failure, run } = useAction();
  return (
    <Dialog
      title="The project was changed by another program"
      onCancel={closeQuestion}
      actions={
        <>
          <Button variant="danger" disabled={busy} onClick={() => void run(reloadProject)}>
            Reload and lose my changes
          </Button>
          <Button variant="primary" disabled={busy} data-autofocus onClick={closeQuestion}>
            Keep working
          </Button>
        </>
      }
    >
      <p>Nothing was saved, so the other program&apos;s changes are safe.</p>
      <ChangedFiles files={files} />
      <p>Reload to continue from the files on disk. Your unsaved changes are then lost.</p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}
