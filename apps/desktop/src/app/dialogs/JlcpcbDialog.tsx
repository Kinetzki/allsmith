import { Button, Dialog } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { type CopperOfSide, isSold, sidesOf, weightsInWords } from "../copperToOrder";
import { closeQuestion, type FilesOfBoard, type Question } from "../shell";
import { HowToWiden, MissingCopper, MOST_NAMED, TooFinePlaces } from "./OrderAdvice";
import { SeveralOrders } from "./SeveralOrders";

/** Only JLCPCB's own picture shows whether every part lies as it should, so the user has to look at it (A535). */
export function JlcpcbDialog({ question }: { question: Extract<Question, { type: "files_for_jlcpcb" }> }) {
  const { path, boards } = question;
  const [only] = boards.length === 1 ? boards : [];
  return (
    <Dialog
      title="The files for JLCPCB are ready"
      width={only ? undefined : "medium"}
      onCancel={closeQuestion}
      actions={
        <Button variant="primary" data-autofocus onClick={closeQuestion}>
          Close
        </Button>
      }
    >
      <p className="ap-files">{path}</p>
      {only ? <Order board={only} /> : <SeveralOrders boards={boards} />}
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

function Order({ board }: { board: FilesOfBoard }) {
  const { without_number, by_hand, copper, too_fine } = board;
  const isOne = without_number.length === 1;
  const sides = sidesOf(copper);
  return (
    <>
      <p>Upload gerbers.zip for the board. If JLCPCB solders the parts as well, also upload bom.csv and cpl.csv.</p>
      {sides.length > 0 && <CopperToChoose sides={sides} />}
      {too_fine.total > 0 && (
        <>
          <TooFinePlaces tooFine={too_fine} sides={sides} />
          <HowToWiden boards={[board]} />
        </>
      )}
      {without_number.length > 0 && (
        <>
          <h3>Without an order number: {namesInWords(without_number)}</h3>
          <p>
            Choose {isOne ? "its part" : "their parts"} on JLCPCB&apos;s page. Or give {isOne ? "it" : "them"} the field{" "}
            <strong>LCSC Part #</strong> with a number such as C25804, and export again.
          </p>
        </>
      )}
      {by_hand.length > 0 && (
        <>
          <h3>You buy and solder yourself</h3>
          <p>{namesInWords(by_hand, MOST_NAMED)}</p>
        </>
      )}
    </>
  );
}

function CopperToChoose({ sides }: { sides: CopperOfSide[] }) {
  return (
    <>
      <h3>Copper</h3>
      {sides.some(isSold) && (
        <p>
          On the order page, choose <strong>{weightsInWords(sides)}</strong>. The files do not say how thick it is.
        </p>
      )}
      <MissingCopper sides={sides} />
      {!sides.every(isSold) && (
        <p>
          Take thinner copper in <strong>Board setup&nbsp;&gt; Layers</strong>, or another manufacturer.
        </p>
      )}
    </>
  );
}
