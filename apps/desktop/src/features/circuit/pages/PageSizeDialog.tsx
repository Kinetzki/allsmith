import { useId, useState } from "react";

import type { CircuitStep } from "../../../shared/contract";
import { Button, Dialog, ErrorNote, LengthInput } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenPage } from "../model/open";

/** For a page that is no usual paper. */
export function PageSizeDialog({ open, onClose }: { open: OpenPage; onClose(): void }) {
  const { project, circuit, page } = open;
  const id = useId();
  const [width, setWidth] = useState<number | undefined>(page.size[0]);
  const [height, setHeight] = useState<number | undefined>(page.size[1]);
  const [refusal, setRefusal] = useState<string>();
  const [hasTried, setTried] = useState(false);
  const [isSent, setSent] = useState(false);

  const send = async () => {
    setTried(true);
    if (isSent || width === undefined || height === undefined) return;
    setSent(true);
    const step: CircuitStep = { type: "change_page", page: page.id, size: [width, height] };
    const reason = await correct(circuit.id, [step], "Change page size");
    setSent(false);
    if (reason === undefined) onClose();
    else setRefusal(reason);
  };

  const missing = (value: number | undefined) => (hasTried && value === undefined ? "Enter a length." : undefined);
  return (
    <Dialog
      title="Page size"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" form={id} variant="primary">
            Set size
          </Button>
        </>
      }
    >
      <form
        id={id}
        className="ci-size"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <LengthInput label="Width" units={project.units} value={width} onChange={setWidth} error={missing(width)} />
        <LengthInput label="Height" units={project.units} value={height} onChange={setHeight} error={missing(height)} />
        {refusal && <ErrorNote>{refusal}</ErrorNote>}
      </form>
    </Dialog>
  );
}
