import { CAPTIONS } from "../../../shared/model/captions";
import { commonTo } from "../../../shared/model/commonTo";
import { CheckProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { captionsOn, showEdits } from "../model/captions";
import type { OpenBoard } from "../model/open";
import { footingsOf, type Standings } from "../model/stands";

/** Whether footprints show their references and values. */
export function CaptionFields({ open, standings }: { open: OpenBoard; standings: Standings }) {
  const { project, board } = open;
  return CAPTIONS.map((caption) => {
    const textOf = captionsOn(project, board, caption);
    return (
      <CheckProperty
        key={caption}
        label={`Show ${caption}`}
        value={commonTo(footingsOf(standings).map((footing) => textOf(footing)?.place.hidden === false))}
        send={(isShown) =>
          correct(board.id, showEdits(standings, caption, textOf, isShown), `${isShown ? "Show" : "Hide"} ${caption}`)
        }
      />
    );
  });
}
