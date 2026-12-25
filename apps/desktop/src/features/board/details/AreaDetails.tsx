import type { Area } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { CheckProperty, TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { plainName } from "../layers/names";
import { copperOf, layersIn } from "../layers/stack";
import { draw } from "../model/edits";
import type { OpenBoard } from "../model/open";
import { CopperFields } from "./CopperFields";
import { KeepoutFields } from "./KeepoutFields";

/** A copper area or a keep-out. Its corners are moved on the board itself. */
export function AreaDetails({ open, area }: { open: OpenBoard; area: Area }) {
  const { board } = open;
  const { kind } = area;
  const set = (changed: Partial<Area>, label = "Change area") =>
    correct(board.id, [draw({ areas: [{ ...area, ...changed }] })], label);
  const layers = layersIn(area.layers, board);
  const cover = (layer: string, isCovered: boolean) =>
    set({ layers: isCovered ? [...layers, layer] : layers.filter((other) => other !== layer) }, "Change layers");
  return (
    <div className="fl-form">
      <TextProperty
        label="Name"
        value={area.name}
        maxLength={LONGEST_NAME}
        send={(name) => set({ name }, "Rename area")}
      />
      {kind.type === "copper" && <CopperFields open={open} kind={kind} send={(next) => set({ kind: next })} />}
      <h4>Layers</h4>
      <div>
        {copperOf(board).map((layer) => (
          <CheckProperty
            key={layer}
            label={plainName(layer)}
            value={layers.includes(layer)}
            send={(isCovered) => cover(layer, isCovered)}
          />
        ))}
      </div>
      {kind.type === "keepout" && (
        <KeepoutFields forbids={kind.forbids} send={(forbids) => set({ kind: { type: "keepout", forbids } })} />
      )}
    </div>
  );
}
