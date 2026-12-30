import { useEffect } from "react";

import type { IconName } from "../../shared/icons/paths";
import { Button, IconButton, ToolButton, useAction, useShortcuts } from "../../shared/ui";
import { chooseTool, editor, pickDxf, type SketchRef, type SketchTool, useEditor } from "./editor";
import { CONSTRAINT_TOOLS } from "./model/constraints";
import { NO_DRAFT } from "./model/drafting";
import { WISH_TOOLS, type WishTool } from "./model/wishes";
import { useHasBody } from "./useSketch";
import { useSketchCommands } from "./useSketchCommands";

const TOOLS: { tool: SketchTool & IconName; label: string; key: string }[] = [
  { tool: "select", label: "Select", key: "S" },
  { tool: "line", label: "Line", key: "L" },
  { tool: "rectangle", label: "Rectangle", key: "R" },
  { tool: "circle", label: "Circle", key: "C" },
  { tool: "arc", label: "Arc", key: "A" },
  { tool: "point", label: "Point", key: "P" },
];

const MORE_TOOLS: { tool: WishTool | "take_edges"; label: string; icon: IconName; key: string }[] = [
  ...WISH_TOOLS,
  { tool: "take_edges", label: "Take edges", icon: "take_edges", key: "E" },
];

export function SketchToolbar({ target }: { target: SketchRef }) {
  const active = useEditor((state) => state.tool);
  const construction = useEditor((state) => state.construction);
  const commands = useSketchCommands(target);
  const picking = useAction();

  const { isLocked, shapes } = commands;
  const hasBody = useHasBody(target);
  const missing: { [tool in SketchTool]?: string | undefined } = {
    mirror: shapes.length > 0 ? undefined : "select what to copy first",
    take_edges: hasBody ? undefined : "no body comes before this sketch",
  };
  const canUse = (tool: SketchTool) => !isLocked && !missing[tool];

  useEffect(() => {
    if (isLocked) editor.set({ tool: "select", draft: NO_DRAFT, input: null, isMoving: false });
  }, [isLocked]);
  useShortcuts({
    ...(!isLocked && {
      ...Object.fromEntries(TOOLS.map(({ tool, key }) => [key.toLowerCase(), () => chooseTool(tool)])),
      ...Object.fromEntries(
        MORE_TOOLS.map(({ tool, key }) => [key.toLowerCase(), () => canUse(tool) && chooseTool(tool)]),
      ),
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
      <div className="sk-tools" role="group" aria-label="More tools">
        {MORE_TOOLS.map(({ tool, label, icon, key }) => (
          <IconButton
            key={tool}
            icon={icon}
            label={missing[tool] ? `${label}: ${missing[tool]}` : label}
            shortcut={key}
            active={active === tool}
            disabled={!canUse(tool)}
            onClick={() => chooseTool(tool)}
          />
        ))}
        <IconButton
          icon="dxf_file"
          label="Insert DXF file"
          active={active === "insert_dxf"}
          disabled={isLocked || picking.busy}
          onClick={() => void picking.run(() => pickDxf(target))}
        />
      </div>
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
