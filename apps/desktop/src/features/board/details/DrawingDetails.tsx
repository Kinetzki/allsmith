import type { BoardDrawing, LayerDrawing, Shape } from "../../../shared/contract";
import { CheckProperty, Facts, LengthProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { shapeFact } from "../model/details";
import { draw } from "../model/edits";
import type { OpenBoard } from "../model/open";
import { NetButton } from "../nets/NetButton";
import { LayerProperty } from "./LayerProperty";
import { NetProperty } from "./NetProperty";

const CLOSED: Shape["type"][] = ["polygon", "rectangle", "circle"];
const isCopper = (layer: string): boolean => layer.endsWith(".Cu");

export function DrawingDetails({ open, drawing: drawn }: { open: OpenBoard; drawing: BoardDrawing }) {
  const { drawing, net } = drawn;
  const send = (changed: Partial<BoardDrawing>, label = "Change drawing") =>
    correct(open.board.id, [draw({ drawings: [{ ...drawn, ...changed }] })], label);
  const set = (changed: Partial<LayerDrawing>) => send({ drawing: { ...drawing, ...changed } });
  return (
    <div className="fl-form">
      <Facts facts={[shapeFact(drawing)]} />
      <LayerProperty
        open={open}
        value={drawing.layer}
        // Only copper belongs to a net.
        send={(layer) => send({ drawing: { ...drawing, layer }, net: isCopper(layer) ? net : null }, "Change layer")}
      />
      <LengthProperty
        label="Width"
        units={open.project.units}
        value={drawing.width}
        send={(width) => set({ width })}
      />
      {CLOSED.includes(drawing.shape.type) && (
        <CheckProperty label="Filled" value={drawing.filled} send={(filled) => set({ filled })} />
      )}
      {isCopper(drawing.layer) && (
        <NetProperty open={open} value={net} send={(next) => send({ net: next }, "Change net")} />
      )}
      <NetButton net={net} />
    </div>
  );
}
