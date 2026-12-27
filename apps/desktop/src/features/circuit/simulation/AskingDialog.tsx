import { type ReactNode, useId } from "react";

import type { Failure } from "../../../shared/ipc/failure";
import { Button, Dialog, ErrorNote } from "../../../shared/ui";

interface AskingDialogProps {
  title: string;
  /** What the button says that goes on. */
  action: string;
  /** Whether there is all that is needed. */
  isReady: boolean;
  failure: Failure | null | undefined;
  onSubmit(): void;
  onCancel(): void;
  width?: "medium" | "wide";
  children: ReactNode;
}

/** A dialog with fields. Enter goes on once everything is there. */
export function AskingDialog({ action, isReady, failure, onSubmit, onCancel, children, ...looks }: AskingDialogProps) {
  const form = useId();
  return (
    <Dialog
      {...looks}
      onCancel={onCancel}
      actions={
        <>
          <Button onClick={onCancel}>Cancel</Button>
          <Button variant="primary" type="submit" form={form} disabled={!isReady}>
            {action}
          </Button>
        </>
      }
    >
      <form
        id={form}
        className="ci-asking"
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit();
        }}
      >
        {children}
      </form>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}
