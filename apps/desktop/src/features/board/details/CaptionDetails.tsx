import { PLACE_OF, placedAt } from "../../../shared/model/captions";
import { Button, type Fact, Facts } from "../../../shared/ui";
import { change } from "../changes";
import type { CaptionItem } from "../model/items";
import type { OpenBoard } from "../model/open";
import { standEdits, standingsAmong } from "../model/stands";
import { CaptionProperty } from "./CaptionProperty";

interface CaptionDetailsProps {
  open: OpenBoard;
  item: CaptionItem;
  facts: Fact[];
}

/** The reference or value of a footprint. That of a component gets other words in the circuit. */
export function CaptionDetails({ open, item, facts }: CaptionDetailsProps) {
  const { board } = open;
  const { caption, owner, of, footing } = item;
  const putBack = () =>
    change(board.id, standEdits(standingsAmong(board, [owner]), () => placedAt(caption, null)), "Put back");
  return (
    <div className="fl-form">
      {"pads" in of && <CaptionProperty open={open} loose={of} caption={caption} />}
      <Facts facts={"pads" in of ? facts : [["Text", of[caption] || "None"], ...facts]} />
      <Button disabled={footing[PLACE_OF[caption]] === null} onClick={() => void putBack()}>
        Put back
      </Button>
    </div>
  );
}
