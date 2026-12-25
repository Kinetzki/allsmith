import { useEffect } from "react";

import type { IconName } from "../../shared/icons/paths";
import { Button, IconButton, ToolButton, useShortcuts } from "../../shared/ui";
import { chooseTool, editor, type SketchRef, type SketchTool, useEditor } from "./editor";
import { CONSTRAINT_TOOLS } from "./model/constraints";
import { NO_DRAFT } from "./model/drafting";
import { useSketchCommands } from "./useSketchCommands";

const TOOLS: { tool: SketchTool & IconName; label: string; key: string }[] = [
  { tool: "select", label: "Select", key: "S" },
  { tool: "line", label: "Line", key: "L" },
  { tool: "rectangle", label: "Rectangle", key: "R" },
  { tool: "circle", label: "Circle", key: "C" },
  { tool: "arc", label: "Arc", key: "A" },
  { tool: "point", label: "Point", key: "P" },
];

export function SketchToolbar({ target }: { target: SketchRef }) {
  const active = useEditor((state) => state.tool);
  const construction = useEditor((state) => state.construction);
  const commands = useSketchCommands(target);

  const { isLocked } = commands;

  useEffect(() => {
    if (isLocked) editor.set({ tool: "select", draft: NO_DRAFT, input: null, isMoving: false });
  }, [isLocked]);
  useShortcuts({
    ...(!isLocked && {
      ...Object.fromEntries(TOOLS.map(({ tool, key }) => [key.toLowerCase(), () => chooseTool(tool)])),
      d: commands.addDimension,
      x: commands.toggleConstruction,
      Delete: commands.remove,
    }),
    Escape: commands.stepBack,
  });

  return (
    <div className="ui-toolbar" role="toolbar" aria-label="Sketch">
      {TOOLS.map(({ tool, label, key }) => (
        <ToolButton
          key={tool}
          icon={tool}
          label={label}
          shortcut={key}
          active={active === tool}
          disabled={isLocked}
          onClick={() => chooseTool(tool)}
        />
      ))}
      <ToolButton
        icon="construction"
        label="Construction"
        shortcut="X"
        active={construction}
        disabled={isLocked}
        onClick={() => void commands.toggleConstruction()}
      />
      <span className="ui-toolbar-divider" />
      <ToolButton
        icon="dimension"
        label="Dimension"
        shortcut="D"
        disabled={!commands.canDimension}
        onClick={commands.addDimension}
      />
      <div className="sk-constraints" role="group" aria-label="Constraints">
        {CONSTRAINT_TOOLS.map(({ tool, label, needs }) => (
          <IconButton
            key={tool}
            icon={tool}
            label={`${label}: select ${needs}`}
            disabled={!commands.canConstrain(tool)}
            onClick={() => void commands.constrain(tool)}
          />
        ))}
      </div>
      <span className="ui-toolbar-divider" />
      <Button variant="primary" icon="check" onClick={() => void commands.finish()}>
        Finish sketch
      </Button>
    </div>
  );
}
