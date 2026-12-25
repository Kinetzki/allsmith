import { useState } from "react";

import type { SkippedFile } from "../contract";
import { Button } from "./controls";
import { Dialog } from "./Dialog";

/** Says how many files of the user's own library are of no use, and shows on demand which and why. */
export function SkippedFiles({ skipped }: { skipped: SkippedFile[] }) {
  const [isOpen, setOpen] = useState(false);
  if (skipped.length === 0) return null;
  const close = () => setOpen(false);
  return (
    <>
      <Button className="ui-skipped" onClick={() => setOpen(true)}>
        {skipped.length === 1 ? "1 file" : `${skipped.length} files`} of your library cannot be read
      </Button>
      {isOpen && (
        <Dialog
          title="Files of your library that cannot be read"
          width="medium"
          onCancel={close}
          actions={
            <Button variant="primary" data-autofocus onClick={close}>
              Close
            </Button>
          }
        >
          <p>Everything else in your library works. The files stay as they are.</p>
          <div className="ui-skipped-files">
            <table className="ui-table" aria-label="Files that cannot be read">
              <thead>
                <tr>
                  <th>File</th>
                  <th>Reason</th>
                </tr>
              </thead>
              <tbody>
                {skipped.map(({ file, reason }) => (
                  <tr key={file}>
                    <td>{file}</td>
                    <td>{reason}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Dialog>
      )}
    </>
  );
}
