import { type ReactNode, useCallback, useEffect } from "react";

import { BoxesLine } from "../../../shared/boxes/Boxes";
import { openDetails } from "../../../shared/state/detailsRequest";
import { keepItems } from "../../../shared/state/itemSelection";
import { useIsActivePane } from "../../../shared/state/pane";
import { ErrorNote } from "../../../shared/ui";
import { edgeHint } from "../EdgeHint";
import { useEditor } from "../editor";
import { itemOf } from "../model/items";
import type { OpenBoard } from "../model/open";
import { RouterPanel } from "../router/RouterPanel";
import { useRouterStage } from "../router/stage";

/** What stands over the 3D view of a board. */
export interface OverSpace {
  controls: ReactNode;
  options: ReactNode;
  /** What to begin with on a board that has nothing to show. */
  emptyHint: ReactNode;
}

interface BoardInSpaceProps {
  open: OpenBoard;
  controls: ReactNode;
  inSpace(over: OverSpace): ReactNode;
}

/** A board in 3D, to look at and to select on. The view itself comes from outside. */
export function BoardInSpace({ open, controls, inSpace }: BoardInSpaceProps) {
  const { project, board } = open;
  const isActive = useIsActivePane();
  const note = useEditor((state) => state.note);
  const stage = useRouterStage(board.id);
  const has = useCallback((item: string) => itemOf(project, board, item) !== undefined, [project, board]);

  useEffect(() => {
    if (isActive) keepItems(has);
  }, [has, isActive]);

  return (
    <>
      <BoxesLine model={{ type: "board", id: board.id }} onOpen={openDetails} />
      {inSpace({
        controls: (
          <>
            {controls}
            {note && <ErrorNote>{note}</ErrorNote>}
          </>
        ),
        options: stage && <RouterPanel open={open} stage={stage} />,
        emptyHint: edgeHint(project, board),
      })}
    </>
  );
}
