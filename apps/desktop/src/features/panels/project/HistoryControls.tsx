import type { HistoryStep } from "../../../shared/contract";
import { redo, undo, useSession } from "../../../shared/state/session";
import { IconButton } from "../../../shared/ui";

interface HistoryControlsProps {
  run(work: () => Promise<unknown>): void;
}

const describe = (verb: string, step: HistoryStep | null | undefined) => {
  if (!step) return `Nothing to ${verb.toLowerCase()}`;
  return `${verb} "${step.label}"${step.actor === "agent" ? " by an agent" : ""}`;
};

export function HistoryControls({ run }: HistoryControlsProps) {
  const previous = useSession((state) => state.snapshot?.undo);
  const next = useSession((state) => state.snapshot?.redo);
  return (
    <>
      <IconButton
        icon="undo"
        label={describe("Undo", previous)}
        shortcut="Ctrl+Z"
        disabled={!previous}
        onClick={() => run(undo)}
      />
      <IconButton icon="redo" label={describe("Redo", next)} shortcut="Ctrl+Y" disabled={!next} onClick={() => run(redo)} />
    </>
  );
}
