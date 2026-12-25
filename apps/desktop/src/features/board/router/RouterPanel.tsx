import type { OpenBoard } from "../model/open";
import { RouterForm } from "./RouterForm";
import { RouterProgress } from "./RouterProgress";
import { RouterResult } from "./RouterResult";
import type { RouterStage } from "./stage";

/** The automatic router over the board that it is for. */
export function RouterPanel({ open, stage }: { open: OpenBoard; stage: RouterStage }) {
  switch (stage) {
    case "preparing":
      return <RouterForm open={open} />;
    case "working":
      return <RouterProgress />;
    case "over":
      return <RouterResult />;
  }
}
