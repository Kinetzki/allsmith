import type { RenderedSheet, ViewId } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import type { DrawingTool } from "../editor";
import { originOf, positionOf } from "../model/axes";
import { keepInLine, sideOf } from "../model/placing";
import { cutPosition } from "../model/sections";
import { type Box, boxAround, contains, pathOf } from "./geometry";

const SIZE: Vec2 = [60, 40];
const OVERHANG = 6;

interface GhostProps {
  tool: DrawingTool;
  sheet: RenderedSheet;
  pointer: Vec2;
  boxes: Map<ViewId, Box>;
}

/** Shows what the next click will do. */
export function Ghost({ tool, sheet, pointer, boxes }: GhostProps) {
  if (tool.type === "base_view") return <rect className="dw-ghost" {...boxAround(pointer, SIZE)} />;
  if (tool.type === "projected_view") {
    const parent = positionOf(sheet, tool.parent);
    if (!parent) return null;
    const at = keepInLine(sideOf(parent, pointer), parent, pointer);
    return (
      <g className="dw-ghost">
        <path d={pathOf([[parent, at]])} />
        <rect {...boxAround(at, SIZE)} />
      </g>
    );
  }
  if (tool.type !== "section_view") return null;
  const box = boxes.get(tool.parent);
  const line = box && cutLine({ tool, box, pointer, sheet });
  return (
    <g className="dw-ghost">
      {line && <path className="dw-cut" d={pathOf([line])} />}
      {tool.cut.at !== undefined && <rect {...boxAround(pointer, SIZE)} />}
    </g>
  );
}

interface CutLine {
  tool: Extract<DrawingTool, { type: "section_view" }>;
  box: Box;
  pointer: Vec2;
  sheet: RenderedSheet;
}

function cutLine({ tool: { cut, parent }, box, pointer, sheet }: CutLine): Vec2[] | undefined {
  const axis = cut.line === "vertical" ? 0 : 1;
  const origin = originOf(sheet, parent);
  if (cut.at !== undefined && !origin) return undefined;
  if (cut.at === undefined && !contains(box, pointer)) return undefined;
  const at = cut.at !== undefined && origin ? origin[axis] + cut.at * sheet.sheet.scale : cutPosition(cut.line, pointer);
  return cut.line === "vertical"
    ? [[at, box.y - OVERHANG], [at, box.y + box.height + OVERHANG]]
    : [[box.x - OVERHANG, at], [box.x + box.width + OVERHANG, at]];
}
