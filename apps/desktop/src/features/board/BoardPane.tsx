import { useCallback, useEffect } from "react";

import type { Board, Project } from "../../shared/contract";
import { FlatPane } from "../../shared/flat/FlatPane";
import { useIsActivePane } from "../../shared/state/pane";
import { useProblemCounts } from "../../shared/state/problemCounts";
import { session } from "../../shared/state/session";
import { Button } from "../../shared/ui";
import { useConnectionsInSight } from "./connections";
import { chooseTool, letGoOfLost, openSettings, resetEditor, SELECT, stepBack, useEditor } from "./editor";
import { hasEdge } from "./model/edge";
import { withParts } from "./model/handling";
import { itemOf } from "./model/items";
import { requestFor } from "./model/open";
import { optionsOf, popupOf } from "./options";
import { SuggestedNote } from "./placement/SuggestedNote";
import { useSuggested } from "./placement/suggest";
import { RouterPanel } from "./router/RouterPanel";
import { useRouterStage } from "./router/stage";
import { BoardSettings } from "./settings/BoardSettings";
import { useBoardTool } from "./useBoardTool";
import { useFootprintPicture } from "./useFootprintPicture";
import { useOpenBoard } from "./useOpenBoard";

/** A board with the layers that the user wants to see. */
export function BoardPane({ project, board }: { project: Project; board: Board }) {
  const isActive = useIsActivePane();
  const open = useOpenBoard(project, board);
  const view = useConnectionsInSight(open.view);
  const { tool: chosen, note, settings } = useEditor((state) => state);
  const picture = useFootprintPicture(chosen.type === "footprint" ? chosen.doing.chosen?.name : undefined);
  const tool = useBoardTool(open, picture);
  const { Escape: putAway = stepBack } = tool.keys ?? {};
  const stage = useRouterStage(board.id);
  const options = stage ? (
    <RouterPanel open={open} stage={stage} />
  ) : (
    optionsOf(chosen, open, () => void putAway(undefined))
  );
  const suggested = useSuggested();
  const isSettled = useProblemCounts(board.id)?.is_settled ?? true;
  const has = useCallback((item: string) => itemOf(project, board, item) !== undefined, [project, board]);
  const marked = useCallback((items: string[]) => withParts(project, board, items), [project, board]);

  useEffect(() => {
    if (isActive) letGoOfLost(has, session.get().snapshot?.revision ?? 0);
  }, [has, isActive]);
  useEffect(() => (isActive ? resetEditor : undefined), [board.id, isActive]);
  useEffect(() => {
    if (isActive && stage === "working") chooseTool(SELECT);
  }, [stage, isActive]);

  return (
    <>
      <FlatPane
        request={requestFor({ board, view })}
        label={`Board ${board.name}`}
        has={has}
        withParts={marked}
        emptyHint={hasEdge(project, board) ? undefined : NO_EDGE}
        isSettling={!isSettled}
        tool={tool}
        grid={open.grid}
        note={note}
        options={
          suggested ? (
            <>
              {options}
              <SuggestedNote open={open} suggested={suggested} />
            </>
          ) : (
            options
          )
        }
        popup={popupOf(chosen, open)}
      />
      {settings && <BoardSettings open={open} tab={settings} />}
    </>
  );
}

const NO_EDGE = (
  <>
    This board has no edge yet. <Button onClick={() => openSettings("edge")}>Set the edge…</Button>
  </>
);
