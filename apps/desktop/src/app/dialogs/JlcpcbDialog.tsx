import { Button, Dialog } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { closeQuestion } from "../shell";

interface JlcpcbDialogProps {
  path: string;
  /** Components for which JLCPCB does not know the part. */
  withoutNumber: string[];
}

/** Only JLCPCB's own picture shows whether every part lies as it should, so the user has to look at it (A535). */
export function JlcpcbDialog({ path, withoutNumber }: JlcpcbDialogProps) {
  const isOne = withoutNumber.length === 1;
  return (
    <Dialog
      title="The files for JLCPCB are ready"
      onCancel={closeQuestion}
      actions={
        <Button variant="primary" data-autofocus onClick={closeQuestion}>
          Close
        </Button>
      }
    >
      <p className="ap-files">{path}</p>
      <p>Upload gerbers.zip for the board. If JLCPCB solders the parts as well, also upload bom.csv and cpl.csv.</p>
      {withoutNumber.length > 0 && (
        <>
          <h3>Without an order number: {namesInWords(withoutNumber)}</h3>
          <p>
            Choose {isOne ? "its part" : "their parts"} on JLCPCB&apos;s page. Or give {isOne ? "it" : "them"} the field{" "}
            <strong>LCSC Part #</strong> with a number such as C25804, and export again.
          </p>
        </>
      )}
      <h3>Before you pay</h3>
      <p>
        JLCPCB shows the board with its parts. Check that each part lies on its pads, with pin 1 and plus at their marks.
      </p>
      <p>
        If a part is turned, give its component the field <strong>JLCPCB turn</strong> with 0, 90, 180 or 270 degrees
        counterclockwise, and export again. Without the field, most chips have 270, most small transistors 180 and all
        others 0.
      </p>
    </Dialog>
  );
}
