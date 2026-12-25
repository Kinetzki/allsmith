import { LengthProperty, SelectProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenBoard } from "../model/open";

/** What a new board can have. One from KiCad can have more, which can only be reduced here. */
const AMOUNTS = [2, 4];

export function LayersTab({ project: { units }, board }: OpenBoard) {
  const { copper_layers, thickness } = board;
  const amounts = [...AMOUNTS];
  for (let more = 6; more <= copper_layers; more += 2) amounts.push(more);
  const set = (changed: { copper_layers?: number; thickness?: number }, label: string) =>
    correct(board.id, [{ type: "set_layers", copper_layers, thickness, ...changed }], label);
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
    </div>
  );
}
