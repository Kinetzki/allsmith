import type { Failure } from "../../shared/ipc/failure";
import { Button, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { closeQuestion, type Question } from "../shell";

/** Stays until a folder is accepted, so that the user can pick one after the other. */
export function FolderRefusedDialog({ question }: { question: Extract<Question, { type: "folder_refused" }> }) {
  const { title, failure, retry } = question;
  const { busy, run } = useAction();
  const written = writtenBefore(failure);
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
      {written.length > 0 && <p>Already written: {namesInWords(written)}.</p>}
      {hasFilesOfOthers(failure) && <p>Only a folder whose files are all as allsmith saved them can be replaced.</p>}
    </Dialog>
  );
}

/** What stands in the folder all the same, when a later file could not be written. */
const writtenBefore = ({ details }: Failure): string[] =>
  typeof details === "object" && details !== null && "written" in details && Array.isArray(details.written)
    ? details.written.map(String)
    : [];

/** What the app says about a whole folder that it does not replace. */
const hasFilesOfOthers = ({ code, details }: Failure): boolean =>
  code === "FILE_EXISTS" && typeof details === "object" && details !== null && "foreign" in details;
