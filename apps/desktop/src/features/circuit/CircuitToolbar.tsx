import { useMemo } from "react";

import type { Circuit, Project } from "../../shared/contract";
import type { IconName } from "../../shared/icons/paths";
import { useRoutedBoard } from "../../shared/state/routing";
import { showSimulation, useIsSimulationOpen } from "../../shared/state/simulationPanel";
import { ToolButton, useShortcuts } from "../../shared/ui";
import { placeComponent } from "./choosing";
import { chooseTool, type CircuitTool, SELECT, stepBack, useEditor } from "./editor";
import { useOpenPage } from "./pages/openPage";
import { NO_NAME } from "./tools/netName";
import { NO_SUPPLY } from "./tools/supply";
import { NO_TEXT } from "./tools/text";
import { NO_WIRE } from "./tools/wire";
import { useCircuitTool } from "./useCircuitTool";
import { WholeCircuit } from "./WholeCircuit";

/** With KiCad's keys, because many users know them. */
const TOOLS: { icon: IconName; label: string; key: string; tool: CircuitTool }[] = [
  { icon: "wire", label: "Wire", key: "W", tool: { type: "wire", doing: NO_WIRE } },
  { icon: "net_name", label: "Net name", key: "L", tool: { type: "net_name", doing: NO_NAME } },
  { icon: "ground", label: "Supply", key: "P", tool: { type: "supply", doing: NO_SUPPLY } },
  { icon: "text", label: "Text", key: "T", tool: { type: "text", doing: NO_TEXT } },
  { icon: "leave_open", label: "Leave open", key: "Q", tool: { type: "leave_open" } },
];

/** What is done at once with whatever is selected or follows the pointer, by the key of the open tool. */
const ACTIONS: { icon: IconName; label: string; shortcut: string; key: string }[] = [
  { icon: "move", label: "Move", shortcut: "M", key: "m" },
  { icon: "turn", label: "Turn", shortcut: "R", key: "r" },
  { icon: "mirror", label: "Mirror", shortcut: "X", key: "x" },
  { icon: "copy", label: "Duplicate", shortcut: "Ctrl+D", key: "ctrl+d" },
  { icon: "delete", label: "Delete", shortcut: "Del", key: "Delete" },
];

/** Always a new one, so that a tool that is chosen again starts anew. */
const choose = (tool: CircuitTool) => chooseTool("doing" in tool ? ({ ...tool, doing: { ...tool.doing } } as CircuitTool) : tool);

/** What can be done on a page, and all of it by key as well. */
export function CircuitToolbar({ project, circuit }: { project: Project; circuit: Circuit }) {
  const page = useOpenPage(circuit);
  const active = useEditor((state) => state.tool);
  const keys = useCircuitTool(useMemo(() => page && { project, circuit, page }, [project, circuit, page]))?.keys;

  const isLocked = useRoutedBoard({ type: "circuit", id: circuit.id }) !== undefined;
  const isSimulating = useIsSimulationOpen(circuit.id);

  useShortcuts({
    a: () => (isLocked ? false : placeComponent()),
    ...Object.fromEntries(TOOLS.map(({ key, tool }) => [key.toLowerCase(), () => (isLocked ? false : choose(tool))])),
    // A tool puts away first what it has in hand.
    Escape: () => (keys?.Escape ? false : stepBack()),
  });

  return (
    <div className="ui-toolbar ci-toolbar" role="toolbar" aria-label="Circuit">
      <ToolButton
        icon="select"
        label="Select"
        shortcut="Esc"
        active={active.type === "select"}
        onClick={() => chooseTool(SELECT)}
      />
      <ToolButton
        icon="symbol"
        label="Place component"
        shortcut="A"
        active={active.type === "place"}
        disabled={isLocked}
        onClick={placeComponent}
      />
      {TOOLS.map(({ key, tool, ...button }) => (
        <ToolButton
          key={key}
          {...button}
          shortcut={key}
          active={active.type === tool.type}
          disabled={isLocked}
          onClick={() => choose(tool)}
        />
      ))}
      <span className="ui-toolbar-divider" />
      {ACTIONS.map(({ key, ...button }) => (
        <ToolButton key={key} {...button} disabled={!keys?.[key]} onClick={() => void keys?.[key]?.(undefined)} />
      ))}
      <span className="ui-toolbar-divider" />
      <ToolButton
        icon="simulation"
        label="Simulate"
        active={isSimulating}
        onClick={() => showSimulation(circuit.id, !isSimulating)}
      />
      <WholeCircuit project={project} circuit={circuit} isLocked={isLocked} />
    </div>
  );
}
