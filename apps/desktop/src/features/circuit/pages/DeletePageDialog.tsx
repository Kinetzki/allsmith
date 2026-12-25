import type { Circuit, Page } from "../../../shared/contract";
import { Button, Dialog } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { componentsOn, isOnlyOn } from "./componentsOn";

interface DeletePageDialogProps {
  circuit: Circuit;
  page: Page;
  onCancel(): void;
  onDelete(): void;
}

export function DeletePageDialog({ circuit, page, onCancel, onDelete }: DeletePageDialogProps) {
  const lost = componentsOn(circuit, page).filter((component) => isOnlyOn(component, page)).length;
  return (
    <Dialog
      title={`Delete "${page.name}"?`}
      onCancel={onCancel}
      actions={
        <>
          <Button variant="danger" onClick={onDelete}>
            Delete page
          </Button>
          <Button variant="primary" data-autofocus onClick={onCancel}>
            Cancel
          </Button>
        </>
      }
    >
      <p>
        {lost === 0
          ? "All components on it have units on other pages as well, and stay there."
          : `${countsInWords([[lost, "component"]])} ${lost === 1 ? "goes" : "go"} with it.`}
      </p>
    </Dialog>
  );
}
