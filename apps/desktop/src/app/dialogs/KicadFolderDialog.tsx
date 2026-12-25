import { Button, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { saveAsKicad } from "../exchange";
import { closeQuestion, type Question } from "../shell";

/** Stays until a folder is accepted, so that the user can pick one after the other. */
export function KicadFolderDialog({ question }: { question: Extract<Question, { type: "kicad_folder_refused" }> }) {
  const { target, failure } = question;
  const { busy, run } = useAction();
  return (
    <Dialog
      title="The KiCad project is not saved yet"
      onCancel={closeQuestion}
      actions={
        <>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy} onClick={() => void run(() => saveAsKicad(target))}>
            Choose another folder…
          </Button>
        </>
      }
    >
      <ErrorNote>{failure.message}</ErrorNote>
      {failure.code === "FILE_EXISTS" && (
        <p>Only a folder whose files are all as allsmith saved them can be replaced. Choose another one, or a new name.</p>
      )}
    </Dialog>
  );
}
