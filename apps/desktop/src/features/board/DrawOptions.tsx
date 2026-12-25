import { Button, type Option, Select } from "../../shared/ui";
import { chooseTool, drawEdge } from "./editor";
import { EDGE } from "./model/edge";
import type { OpenBoard } from "./model/open";
import { type Drawing, type DrawnShape, newDrawingTool } from "./tools/draw";

const SHAPES: Option<DrawnShape>[] = [
  { value: "line", label: "Line" },
  { value: "rectangle", label: "Rectangle" },
  { value: "circle", label: "Circle" },
];

/** What is drawn next. The edge of the board is no drawing, but it can be drawn from here. */
export function DrawOptions({ open, doing }: { open: OpenBoard; doing: Drawing }) {
  return (
    <div className="bd-options">
      {open.view.top === EDGE ? (
        <Button onClick={drawEdge}>Edge of the board</Button>
      ) : (
        <Select
          label="Shape"
          value={doing.shape}
          options={SHAPES}
          onChange={(shape) => chooseTool({ type: "draw", doing: newDrawingTool(shape) })}
        />
      )}
    </div>
  );
}
