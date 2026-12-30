import type { TooFine } from "../../shared/contract";
import { sentence } from "../../shared/ipc/failure";
import { micrometres } from "../../shared/model/copper";
import { fileName } from "../../shared/model/fileName";
import { countsInWords, namesInWords } from "../../shared/units/count";
import { type CopperOfSide, isSold, sidesOf } from "../copperToOrder";
import type { FilesOfBoard } from "../shell";

/** So many parts are named in full for the user to buy (A548). */
export const MOST_NAMED = 20;
/** So few that they are read before the order (A544). */
const MOST_SHOWN = 5;
/** In oz/ft². JLCPCB makes no finer tracks in copper that is lighter than this (F112). */
const FINEST_FROM = 1;

export function MissingCopper({ sides }: { sides: CopperOfSide[] }) {
  return sides
    .filter((side) => !isSold(side))
    .map(({ thickness, where }) => (
      <p key={where}>
        JLCPCB has no copper as thick as the {micrometres(thickness)} that this board has{where}.
      </p>
    ));
}

/** Without copper as thick as the board's, the places are those for the thickest that there is (A543). */
export function TooFinePlaces({ tooFine: { total, worst }, sides }: { tooFine: TooFine; sides: CopperOfSide[] }) {
  const shown = worst.slice(0, MOST_SHOWN);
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
    </>
  );
}

export function HowToWiden({ boards }: { boards: FilesOfBoard[] }) {
  const helped = boards.filter(wouldThinnerHelp).map(({ path }) => fileName(path));
  return (
    <p>
      Make these tracks and gaps wider
      {helped.length > 0 && (
        <>
          , or choose thinner copper{helped.length < boards.length && ` for ${namesInWords(helped, Infinity)}`} in{" "}
          <strong>Board setup&nbsp;&gt; Layers</strong>
        </>
      )}
      . To see each of them in the list of problems, raise the smallest values in{" "}
      <strong>Board setup&nbsp;&gt; Rules</strong>.
    </p>
  );
}

const wouldThinnerHelp = ({ copper }: FilesOfBoard): boolean =>
  sidesOf(copper).some(({ ounces }) => ounces === null || ounces > FINEST_FROM);
