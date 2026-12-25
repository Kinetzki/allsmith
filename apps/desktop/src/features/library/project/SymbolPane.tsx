import { useMemo, useState } from "react";

import type { CircuitSymbol } from "../../../shared/contract";
import { unitName } from "../../../shared/model/symbolUnits";
import { Select } from "../../../shared/ui";
import { correctSymbol, type OnFailure } from "./corrections";
import { EditTable } from "./EditTable";
import { PartPicture } from "./PartPicture";
import { PinCells } from "./PinCells";
import { pinLines } from "./rows";
import { useActiveRow } from "./useActiveRow";

/** A symbol of the project, one of its units at a time, and the pins of all of them. */
export function SymbolPane({ symbol, onFailure }: { symbol: CircuitSymbol; onFailure: OnFailure }) {
  const { id, name, units } = symbol;
  const [chosen, setChosen] = useState(1);
  const unit = Math.min(chosen, units.length);
  const lines = useMemo(() => pinLines(symbol), [symbol]);
  const { marked, onPick, table } = useActiveRow(lines, (line) => {
    if (!line.units.includes(unit)) setChosen(line.units[0] ?? 1);
  });
  const correct = correctSymbol(id, onFailure);
  const names = units.map((_, index) => unitName(symbol, index + 1));
  const hasUnits = units.length > 1;
  return (
    <div className="lb-open">
      <PartPicture
        {...{ id, name, unit, marked, onPick }}
        part={{ type: "symbol", symbol: id }}
        options={
          hasUnits && (
            <Select
              label="Unit"
              value={String(unit)}
              options={names.map((label, index) => ({ value: String(index + 1), label }))}
              onChange={(next) => setChosen(Number(next))}
            />
          )
        }
      />
      <EditTable title="Pins" columns={["Number", "Name", "Kind", ...(hasUnits ? ["Unit"] : [])]} {...table}>
        {(line) => (
          <>
            <PinCells {...{ line, lines, correct }} />
            {hasUnits && <td>{line.units.map((number) => names[number - 1]).join(", ")}</td>}
          </>
        )}
      </EditTable>
    </div>
  );
}
