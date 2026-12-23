import type { Command } from "../../../shared/contract";
import { apply } from "../../../shared/state/session";
import { useAction } from "../../../shared/ui";

/** Sends small edits from a list. A refusal stays visible until the next edit. */
export function useEdits() {
  const { failure, run } = useAction();
  return { failure, edit: (...commands: Command[]) => void run(() => apply(commands)) };
}
