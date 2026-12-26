import { useCallback, useEffect, useMemo } from "react";

import type { Circuit, Project } from "../../shared/contract";
import { FlatPane } from "../../shared/flat/FlatPane";
import { useIsActivePane } from "../../shared/state/pane";
import { useRoutedBoard } from "../../shared/state/routing";
import { chooseTool, leavePage, letGoOfLost, resetEditor, SELECT, stepBack, useEditor } from "./editor";
import { JoinDialog } from "./JoinDialog";
import { withCaptions } from "./model/anchors";
import { isEmpty, itemOf } from "./model/items";
import { GRID, type OpenPage, requestFor } from "./model/open";
import { optionsOf } from "./options";
import { useOpenPage } from "./pages/openPage";
import { PageBar } from "./pages/PageBar";
import { symbolInHand, useCircuitTool } from "./useCircuitTool";
import { useSymbolPicture } from "./useSymbolPicture";

/** The open page of a circuit, with the way to the others. */
export function CircuitPane({ project, circuit }: { project: Project; circuit: Circuit }) {
  const isActive = useIsActivePane();
  const page = useOpenPage(circuit);
  const open = useMemo((): OpenPage | undefined => page && { project, circuit, page }, [project, circuit, page]);
  const has = useCallback((item: string) => open !== undefined && itemOf(open, item) !== undefined, [open]);
  const marked = useCallback((items: string[]) => (open ? withCaptions(open, items) : items), [open]);
  const { tool: chosen, note, questions } = useEditor((state) => state);
  const tool = useCircuitTool(open, useSymbolPicture(symbolInHand(chosen, open)));
  const [question] = questions;
  const isLocked = useRoutedBoard({ type: "circuit", id: circuit.id }) !== undefined;

  useEffect(() => {
    if (isActive) letGoOfLost(has);
  }, [has, isActive]);
  useEffect(() => (isActive ? leavePage : undefined), [page?.id, isActive]);
  useEffect(() => (isActive ? resetEditor : undefined), [isActive]);
  useEffect(() => {
    if (isActive && isLocked) chooseTool(SELECT);
  }, [isLocked, isActive]);

  if (!open || !page) return <p className="ci-no-page">This circuit has no pages yet.</p>;
  const { Escape: putAway = stepBack } = tool?.keys ?? {};
  return (
    <div className="ci-pane">
      <FlatPane
        request={requestFor({ circuit, page })}
        label={`Page ${page.name}`}
        has={has}
        withParts={marked}
        emptyHint={isEmpty(circuit, page) ? "There is nothing on this page yet." : undefined}
        tool={tool}
        grid={GRID}
        note={note}
        options={optionsOf(chosen, open, () => void putAway(undefined))}
      />
      <PageBar open={open} isLocked={isLocked} />
      {question && <JoinDialog {...question} />}
    </div>
  );
}
