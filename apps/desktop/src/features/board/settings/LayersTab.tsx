import type { BoardEdit } from "../../../shared/contract";
import { copperOf, copperOnOffer, formatCopper } from "../../../shared/model/copper";
import { LengthProperty, SelectProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenBoard } from "../model/open";

/** What a new board can have. One from KiCad can have more, which can only be reduced here. */
const AMOUNTS = [2, 4];

type Layers = Omit<Extract<BoardEdit, { type: "set_layers" }>, "type">;

export function LayersTab({ project: { units }, board }: OpenBoard) {
  const { copper_layers, thickness } = board;
  const copper_thickness = copperOf(board);
  const amounts = [...AMOUNTS];
  for (let more = 6; more <= copper_layers; more += 2) amounts.push(more);
  const set = (changed: Partial<Layers>, label: string) =>
    correct(board.id, [{ type: "set_layers", copper_layers, thickness, copper_thickness, ...changed }], label);
  const copper = (label: string, side: keyof typeof copper_thickness) => (
    <SelectProperty
      label={label}
      value={String(copper_thickness[side])}
      options={copperOnOffer(copper_thickness[side]).map((mm) => ({ value: String(mm), label: formatCopper(mm) }))}
      send={(mm) => set({ copper_thickness: { ...copper_thickness, [side]: Number(mm) } }, "Change copper thickness")}
    />
  );
  return (
    <div className="bd-settings">
      <SelectProperty
        label="Copper layers"
        value={String(copper_layers)}
        options={amounts.map((amount) => ({ value: String(amount), label: String(amount) }))}
        send={(amount) => set({ copper_layers: Number(amount) }, "Change copper layers")}
      />
      <LengthProperty
        label="Thickness"
        units={units}
        value={thickness}
        hint="Of the whole board, with its copper."
        send={(next) => set({ thickness: next }, "Change thickness")}
      />
      {copper("Copper outside", "outer")}
      {copper_layers > 2 && copper("Copper inside", "inner")}
    </div>
  );
}
