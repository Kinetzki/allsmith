import type { LeftOut } from "../../../shared/contract";
import { Button, Dialog } from "../../../shared/ui";
import { LeftOutTable, UNKNOWN_HERE } from "./LeftOutTable";

interface LeftOutReportProps {
  title: string;
  /** Over the table, with what it means for the user. */
  heading?: string;
  note?: string;
  leftOut: LeftOut[];
  onClose(): void;
}

/** What could not come along on the way into the project, or out of it. */
export function LeftOutReport({
  title,
  heading = "Left out",
  note = UNKNOWN_HERE,
  leftOut,
  onClose,
}: LeftOutReportProps) {
  return (
    <Dialog
      title={title}
      onCancel={onClose}
      actions={
        <Button variant="primary" data-autofocus onClick={onClose}>
          Close
        </Button>
      }
    >
      <LeftOutTable title={heading} note={note} leftOut={leftOut} />
    </Dialog>
  );
}
