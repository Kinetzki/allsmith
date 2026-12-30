import { useState } from "react";

import type { Circuit, Project } from "../../shared/contract";
import { useItemSelection } from "../../shared/state/itemSelection";
import { ToolButton } from "../../shared/ui";
import { componentsAmong } from "./model/components";
import { PlugsDialog } from "./PlugsDialog";
import { RenumberDialog } from "./RenumberDialog";

/** What is about the whole circuit rather than its open page. Both begin with what is selected there. */
export function WholeCircuit({ project, circuit, isLocked }: { project: Project; circuit: Circuit; isLocked: boolean }) {
  const [dialog, setDialog] = useState<"renumber" | "plugs">();
  const selected = componentsAmong(circuit, useItemSelection((state) => state.selected));
  const close = () => setDialog(undefined);
  return (
    <>
      <ToolButton
        icon="renumber"
        label="Renumber…"
        disabled={isLocked || circuit.components.length === 0}
        onClick={() => setDialog("renumber")}
      />
      <ToolButton icon="cable" label="Compare plugs…" onClick={() => setDialog("plugs")} />
      {dialog === "renumber" && <RenumberDialog circuit={circuit} selected={selected} onClose={close} />}
      {dialog === "plugs" && <PlugsDialog project={project} circuit={circuit} selected={selected} onClose={close} />}
    </>
  );
}
