import type { RecoveryAnswer } from "../../shared/contract";
import { useSession } from "../../shared/state/session";
import { Button, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { answerRecovery } from "../projects";
import { closeQuestion } from "../shell";

/** Decides about work that a crash left behind. Nothing of it is ever cleared without an answer. */
export function RecoveryDialog({ saveAfter }: { saveAfter: (() => Promise<void>) | undefined }) {
  const recovery = useSession((state) => state.project?.recovery);
  const { busy, failure, run } = useAction();
  const answer = (chosen: RecoveryAnswer) => void run(() => answerRecovery(chosen, saveAfter));

  if (recovery === "damaged") {
    return (
      <Dialog
        title={saveAfter ? "Discard the damaged recovery record?" : "Unsaved work cannot be restored"}
        onCancel={closeQuestion}
        actions={
          <>
            <Button variant="danger" disabled={busy} onClick={() => answer("discard")}>
              {saveAfter ? "Discard it and save" : "Discard the record"}
            </Button>
            <Button variant="primary" disabled={busy} data-autofocus onClick={closeQuestion}>
              {saveAfter ? "Do not save" : "Keep it for now"}
            </Button>
          </>
        }
      >
        <p>
          allsmith closed unexpectedly, and its record of unsaved work is damaged. The project itself opened as it was
          last saved.
        </p>
        <p>
          While the record is kept you can go on working, but new work is not protected against a crash and cannot be
          saved. Discarding the record cannot be undone.
        </p>
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
      </Dialog>
    );
  }
  return (
    <Dialog
      title="Restore unsaved work?"
      actions={
        <>
          <Button variant="danger" disabled={busy} onClick={() => answer("discard")}>
            Discard it
          </Button>
          <Button variant="primary" disabled={busy} data-autofocus onClick={() => answer("restore")}>
            Restore
          </Button>
        </>
      }
    >
      <p>allsmith closed before this project was saved. The changes since the last save can be restored.</p>
      <p>Discarding them cannot be undone.</p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}
