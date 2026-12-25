import { useCallback, useEffect } from "react";

import type { Board, Project } from "../../shared/contract";
import { FlatPane } from "../../shared/flat/FlatPane";
import type { Vec2 } from "../../shared/geometry/vector";
import { useProblemCounts } from "../../shared/state/problemCounts";
import { session } from "../../shared/state/session";
import { Button } from "../../shared/ui";
import { useConnectionsInSight } from "./connections";
import { chooseTool, letGoOfLost, openSettings, resetEditor, SELECT, stepBack, useEditor } from "./editor";
import { hasEdge } from "./model/edge";
import { footprintAround } from "./model/extent";
import { withPads } from "./model/handling";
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
  const around = useCallback((at: Vec2) => footprintAround(open, at), [open]);
  const withParts = useCallback((items: string[]) => withPads(project, board, items), [project, board]);

  useEffect(() => letGoOfLost(has, session.get().snapshot?.revision ?? 0), [has]);
  useEffect(() => resetEditor, [board.id]);
  useEffect(() => {
    if (stage === "working") chooseTool(SELECT);
  }, [stage]);

  return (
    <>
      <FlatPane
        request={requestFor({ board, view })}
        label={`Board ${board.name}`}
        {...{ has, around, withParts }}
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
