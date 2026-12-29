import type { Failure } from "../../shared/ipc/failure";
import { Button, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { closeQuestion, type Question } from "../shell";

/** Stays until a folder is accepted, so that the user can pick one after the other. */
export function FolderRefusedDialog({ question }: { question: Extract<Question, { type: "folder_refused" }> }) {
  const { title, failure, retry } = question;
  const { busy, run } = useAction();
  return (
    <Dialog
      title={title}
      onCancel={closeQuestion}
      actions={
        <>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy} onClick={() => void run(retry)}>
            Choose another folder…
          </Button>
        </>
      }
    >
      <ErrorNote>{failure.message}</ErrorNote>
      {hasFilesOfOthers(failure) && (
        <p>Only a folder whose files are all as allsmith saved them can be replaced. Choose another one, or a new name.</p>
      )}
    </Dialog>
  );
}

/** What the app says about a whole folder that it does not replace. */
const hasFilesOfOthers = ({ code, details }: Failure): boolean =>
  code === "FILE_EXISTS" && typeof details === "object" && details !== null && "foreign" in details;
