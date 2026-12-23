import { Button, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { answerRecovery } from "../projects";
import { ask } from "../shell";
import { ChangedFiles } from "./ChangedFiles";

interface Props {
  files: string[];
  saveAfter: (() => Promise<void>) | undefined;
}

/** Comes after "Restore" when another program changed the files that the unsaved work builds on. */
export function RestoreOverChangesDialog({ files, saveAfter }: Props) {
  const { busy, failure, run } = useAction();
  const goBack = () => ask({ type: "recovery", saveAfter });
  return (
    <Dialog
      title="Restore over newer files?"
      onCancel={goBack}
      actions={
        <>
          <Button
            variant="danger"
            disabled={busy}
            onClick={() => void run(() => answerRecovery("restore_over_changes", saveAfter))}
          >
            Restore anyway
          </Button>
          <Button variant="primary" disabled={busy} data-autofocus onClick={goBack}>
            Go back
          </Button>
        </>
      }
    >
      <p>Another program changed these files after your last save:</p>
      <ChangedFiles files={files} />
      <p>
        Your unsaved work replaces the changes in every file that it touched too. Nothing is written until you save, and
        Undo brings back the files as they are now.
      </p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}
