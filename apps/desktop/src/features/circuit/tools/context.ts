import type { CircuitStep } from "../../../shared/contract";
import type { Answer } from "../../../shared/flat/tool";
import type { OpenPage } from "../model/open";

/** What a tool of a page works with. `S` says how far the user has come with it. */
export interface ToolContext<S> {
  open: OpenPage;
  become(next: S): void;
  /** Asks for one change. `label` is what its undo step is called. */
  send(steps: CircuitStep[], label: string): Answer;
}
