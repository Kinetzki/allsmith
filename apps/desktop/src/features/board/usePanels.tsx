import type { ReactNode } from "react";

import { useEditor } from "./editor";
import { OpenForm } from "./forms";
import type { OpenBoard } from "./model/open";
import { optionsOf } from "./options";
import { SuggestedNote } from "./placement/SuggestedNote";
import { useSuggested } from "./placement/suggest";
import { RouterPanel } from "./router/RouterPanel";
import { useRouterStage } from "./router/stage";
import { WorkNote } from "./work/WorkNote";

/** What stands over a board: what the app has to be told, and below it what became of the last wishes. */
export function usePanels(open: OpenBoard, onEscape: () => void): ReactNode {
  const { tool, form, work } = useEditor((state) => state);
  const stage = useRouterStage(open.board.id);
  const suggested = useSuggested();
  const question = () => {
    if (form && tool.type === "select" && stage !== "working") return <OpenForm open={open} name={form} />;
    return stage ? <RouterPanel open={open} stage={stage} /> : optionsOf(tool, open, onEscape);
  };
  const first = question();
  // Without any of them there must be nothing at all, because even an empty box would cover a piece of the board.
  if (!first && !suggested && !work) return undefined;
  return (
    <>
      {first}
      {suggested && <SuggestedNote open={open} suggested={suggested} />}
      {work && <WorkNote open={open} work={work} />}
    </>
  );
}
