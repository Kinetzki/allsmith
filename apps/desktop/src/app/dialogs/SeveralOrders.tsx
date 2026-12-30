import { fileName } from "../../shared/model/fileName";
import { type Fact, Facts } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { isSold, sidesOf, weightsInWords } from "../copperToOrder";
import type { FilesOfBoard } from "../shell";
import { HowToWiden, MissingCopper, MOST_NAMED, TooFinePlaces } from "./OrderAdvice";

/** What goes for every order stands there once (A593). */
export function SeveralOrders({ boards }: { boards: FilesOfBoard[] }) {
  const tooFine = boards.filter(({ too_fine }) => too_fine.total > 0);
  const isCopperMissing = !boards.flatMap(({ copper }) => sidesOf(copper)).every(isSold);
  const isNumberMissing = boards.some(({ without_number }) => without_number.length > 0);
  return (
    <>
      <p>
        Each board has a folder and is an order of its own. Upload its gerbers.zip. If JLCPCB solders the parts as well,
        also upload its bom.csv and cpl.csv. The files do not say how thick the copper is, so choose it on the order
        page.
      </p>
      {boards.map((board) => (
        <Order key={board.path} board={board} />
      ))}
      {(isCopperMissing || tooFine.length > 0 || isNumberMissing) && <h3>What you can do</h3>}
      {isCopperMissing && (
        <p>
          For copper that JLCPCB does not have, take thinner copper in <strong>Board setup&nbsp;&gt; Layers</strong>, or
          another manufacturer.
        </p>
      )}
      {tooFine.length > 0 && <HowToWiden boards={tooFine} />}
      {isNumberMissing && (
        <p>
          Choose the parts without an order number on JLCPCB&apos;s page. Or give their components the field{" "}
          <strong>LCSC Part #</strong> with a number such as C25804, and export again.
        </p>
      )}
    </>
  );
}

function Order({ board: { path, without_number, by_hand, copper, too_fine } }: { board: FilesOfBoard }) {
  const sides = sidesOf(copper);
  const facts: Fact[] = [
    ["Copper", weightsInWords(sides)],
    ["Without an order number", namesInWords(without_number)],
    ["You buy and solder yourself", namesInWords(by_hand, MOST_NAMED)],
  ];
  return (
    <section className="ap-order">
      <h3>{fileName(path)}</h3>
      <Facts facts={facts.filter(([, value]) => value !== "")} />
      <MissingCopper sides={sides} />
      {too_fine.total > 0 && <TooFinePlaces tooFine={too_fine} sides={sides} />}
    </section>
  );
}
