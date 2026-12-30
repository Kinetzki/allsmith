import { type ReactNode, useCallback, useEffect } from "react";

import { FlatPane } from "../../shared/flat/FlatPane";
import { useIsActivePane } from "../../shared/state/pane";
import { useProblemCounts } from "../../shared/state/problemCounts";
import { session } from "../../shared/state/session";
import { useConnectionsInSight } from "./connections";
import { edgeHint } from "./EdgeHint";
import { chooseTool, letGoOfLost, resetEditor, SELECT, stepBack, useEditor } from "./editor";
import { useFlatSight } from "./look/flatSights";
import { withParts } from "./model/handling";
import { itemOf } from "./model/items";
import { type OpenBoard, requestFor } from "./model/open";
import { useLitNet } from "./nets/useLitNet";
import { popupOf } from "./options";
import { useRouterStage } from "./router/stage";
import { useBoardTool } from "./useBoardTool";
import { useFootprintPicture } from "./useFootprintPicture";
import { usePanels } from "./usePanels";

/** A board with the layers that the user wants to see, to work on. `controls` stand in its upper right corner. */
export function FlatBoard({ open, controls }: { open: OpenBoard; controls: ReactNode }) {
  const { project, board } = open;
  const isActive = useIsActivePane();
  const view = useConnectionsInSight(open.view);
  const { tool: chosen, note } = useEditor((state) => state);
  const picture = useFootprintPicture(chosen.type === "footprint" ? chosen.doing.chosen?.name : undefined);
  const tool = useBoardTool(open, picture);
  const { Escape: putAway = stepBack } = tool.keys ?? {};
  const panels = usePanels(open, () => void putAway(undefined));
  const stage = useRouterStage(board.id);
  const sight = useFlatSight(board.id);
  const lit = useLitNet(open);
  const isSettled = useProblemCounts(board.id)?.is_settled ?? true;
  const has = useCallback((item: string) => itemOf(project, board, item) !== undefined, [project, board]);
  const marked = useCallback((items: string[]) => withParts(project, board, items), [project, board]);

  useEffect(() => {
    if (isActive) letGoOfLost(has, session.get().snapshot?.revision ?? 0);
  }, [has, isActive]);
  // Tools rest in 3D, so they end here. Not on the way back, because "Place" brings one along from there.
  useEffect(() => (isActive ? resetEditor : undefined), [isActive]);
  useEffect(() => {
    if (isActive && stage === "working") chooseTool(SELECT);
  }, [stage, isActive]);

  return (
    <FlatPane
      request={requestFor({ board, view })}
      label={`Board ${board.name}`}
      has={has}
      withParts={marked}
      emptyHint={edgeHint(project, board)}
      isSettling={!isSettled}
      tool={tool}
      lit={lit}
      grid={open.grid}
      note={note}
      controls={controls}
      options={panels}
      popup={popupOf(chosen, open)}
      memory={sight}
    />
  );
}
