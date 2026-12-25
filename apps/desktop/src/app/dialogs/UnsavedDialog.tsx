import { useEffect } from "react";

import { backend } from "../../shared/ipc/backend";
import { isRouting } from "../../shared/model/routing";
import { useRouting } from "../../shared/state/routing";
import { useSession } from "../../shared/state/session";
import { Button, Dialog, useAction } from "../../shared/ui";
import { saveProject } from "../projects";
import { attempt, closeQuestion, closeQuestionOf, type Question } from "../shell";

export function UnsavedDialog({ question }: { question: Extract<Question, { type: "unsaved" }> }) {
  const name = useSession((state) => state.snapshot?.project.name);
  const isRouted = useRouting(({ report }) => isRouting(report));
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
      {isRouted && <p>The router is still working. If you save, it stops, and what it has routed until then is kept.</p>}
      <p>Without saving, everything since the last save is lost{isRouted && ", and so is the work of the router"}.</p>
    </Dialog>
  );
}
