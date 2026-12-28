import { layerColors } from "../../../shared/contract";
import type { OpenBoard } from "../model/open";
import { type Rest, ToolbarSelect } from "../ToolbarSelect";
import { bringToTop } from "./choice";
import { plainName } from "./names";
import { copperOf } from "./stack";

/** The layer on top, which is the one that is worked on. All copper can be chosen here, and the rest in the list. */
export function TopLayer({ open: { board, view }, rest }: { open: OpenBoard; rest: Rest }) {
  const copper = copperOf(board);
  const top = view.top ?? copper[0] ?? "";
  const layers = copper.includes(top) ? copper : [...copper, top];
  return (
    <ToolbarSelect
      label="Layer"
      title="The layer on top. Page Up for the front, Page Down for the back, + and - for the next ones."
      value={top}
      options={layers.map((layer) => ({ value: layer, label: plainName(layer) }))}
      onChange={(layer) => bringToTop(board.id, layer)}
      mark={<span className="bd-color" style={{ background: layerColors[top] }} />}
      {...rest}
    />
  );
}
