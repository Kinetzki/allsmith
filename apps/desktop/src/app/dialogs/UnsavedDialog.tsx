import { useEffect } from "react";

import { backend } from "../../shared/ipc/backend";
import { useSession } from "../../shared/state/session";
import { Button, Dialog, useAction } from "../../shared/ui";
import { saveProject } from "../projects";
import { attempt, closeQuestion, closeQuestionOf, type Question } from "../shell";

export function UnsavedDialog({ question }: { question: Extract<Question, { type: "unsaved" }> }) {
  const name = useSession((state) => state.snapshot?.project.name);
  const { busy, run } = useAction();
  // For every request once, also when this dialog is already open.
  useEffect(() => void attempt(backend.window.isAsking), [question]);

  /** Closes the dialog either way. What went wrong is then said in the window, beside what is still open. */
  const answer = (work: () => Promise<void>) =>
    void run(async () => {
      await work();
      closeQuestionOf("unsaved");
    });
  const discardAndLeave = () => answer(() => attempt(() => question.proceed(true)));
  const saveAndLeave = () => answer(() => saveProject(() => question.proceed(false)));

  return (
    <Dialog
      title={`Save the changes to ${name ?? "the project"}?`}
      onCancel={closeQuestion}
      actions={
        <>
          <Button variant="danger" disabled={busy} onClick={discardAndLeave}>
            Discard
          </Button>
          <Button disabled={busy} onClick={closeQuestion}>
            Cancel
          </Button>
          <Button variant="primary" disabled={busy} data-autofocus onClick={saveAndLeave}>
            Save
          </Button>
        </>
      }
    >
      <p>Without saving, everything since the last save is lost.</p>
    </Dialog>
  );
}
