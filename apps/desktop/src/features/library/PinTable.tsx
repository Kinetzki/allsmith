import { useMemo } from "react";

import type { CircuitSymbol } from "../../shared/contract";
import { compareNames } from "../../shared/flat/listing";
import { unitName } from "../../shared/model/symbolUnits";

/** The pins of all units, in the order of their numbers. */
export function PinTable({ symbol }: { symbol: CircuitSymbol }) {
  const hasUnits = symbol.units.length > 1;
  const pins = useMemo(() => {
    const all = symbol.units.flatMap(({ pins }, index) => pins.map((pin) => ({ pin, unit: unitName(symbol, index + 1) })));
    return all.toSorted((a, b) => compareNames(a.pin.number, b.pin.number));
  }, [symbol]);
  return (
    <div className="lb-table">
      <table className="ui-table" aria-label="Pins">
        <thead>
          <tr>
            <th>Number</th>
            <th>Name</th>
            <th>Kind</th>
            {hasUnits && <th>Unit</th>}
          </tr>
        </thead>
        <tbody>
          {pins.map(({ pin: { number, name, kind }, unit }, index) => (
            <tr key={index}>
              <td>{number}</td>
              <td>{name}</td>
              <td>{kind.replaceAll("_", " ")}</td>
              {hasUnits && <td>{unit}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
