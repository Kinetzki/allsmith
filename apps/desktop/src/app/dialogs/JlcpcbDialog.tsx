import type { TooFine } from "../../shared/contract";
import { sentence } from "../../shared/ipc/failure";
import { micrometres } from "../../shared/model/copper";
import { Button, Dialog } from "../../shared/ui";
import { countsInWords, namesInWords } from "../../shared/units/count";
import { type CopperOfSide, copperInWords, sidesOf } from "../copperToOrder";
import { closeQuestion, type Question } from "../shell";

/** So few that they are read before the order (A544). */
const MOST_SHOWN = 5;
/** So many parts are named in full for the user to buy (A548). */
const MOST_NAMED = 20;
/** In oz/ft². JLCPCB makes no finer tracks in copper that is lighter than this (F112). */
const FINEST_FROM = 1;

/** Only JLCPCB's own picture shows whether every part lies as it should, so the user has to look at it (A535). */
export function JlcpcbDialog({ question }: { question: Extract<Question, { type: "files_for_jlcpcb" }> }) {
  const { path, without_number, by_hand, copper, too_fine } = question;
  const isOne = without_number.length === 1;
  const sides = copper ? sidesOf(copper) : [];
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
      {sides.length > 0 && <CopperToChoose sides={sides} />}
      {too_fine.total > 0 && <TooFineForCopper tooFine={too_fine} sides={sides} />}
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

const isSold = ({ ounces }: CopperOfSide): boolean => ounces !== null;

function CopperToChoose({ sides }: { sides: CopperOfSide[] }) {
  const sold = sides.filter(isSold);
  const missing = sides.filter((side) => !isSold(side));
  return (
    <>
      <h3>Copper</h3>
      {sold.length > 0 && (
        <p>
          On the order page, choose <strong>{copperInWords(sold, ({ ounces }) => `${ounces}\u00a0oz`)}</strong>. The files
          do not say how thick it is.
        </p>
      )}
      {missing.map(({ thickness, where }) => (
        <p key={where}>
          JLCPCB has no copper as thick as the {micrometres(thickness)} that this board has{where}.
        </p>
      ))}
      {missing.length > 0 && (
        <p>
          Take thinner copper in <strong>Board setup&nbsp;&gt; Layers</strong>, or another manufacturer.
        </p>
      )}
    </>
  );
}

/** Without copper as thick as the board's, the places are those for the thickest that there is (A543). */
function TooFineForCopper({ tooFine: { total, worst }, sides }: { tooFine: TooFine; sides: CopperOfSide[] }) {
  const shown = worst.slice(0, MOST_SHOWN);
  const wouldThinnerHelp = sides.some(({ ounces }) => ounces === null || ounces > FINEST_FROM);
  return (
    <>
      <h3>
        {countsInWords([[total, "place"]])} {total === 1 ? "is" : "are"} too fine{" "}
        {sides.every(isSold) ? "for this copper" : "for the copper that JLCPCB has"}
      </h3>
      <ul className="ap-errors">
        {shown.map(({ text }, index) => (
          <li key={index}>{sentence(text)}</li>
        ))}
      </ul>
      {total > shown.length && <p>and {total - shown.length} more</p>}
      <p>
        Make these tracks and gaps wider
        {wouldThinnerHelp && (
          <>
            , or choose thinner copper in <strong>Board setup&nbsp;&gt; Layers</strong>
          </>
        )}
        . To see each of them in the list of problems, raise the smallest values in{" "}
        <strong>Board setup&nbsp;&gt; Rules</strong>.
      </p>
    </>
  );
}
