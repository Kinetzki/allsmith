import { useMemo } from "react";

import type { Pad } from "../../shared/contract";
import { compareNames } from "../../shared/flat/listing";

/** The pads in the order of their numbers. Those without a number, such as holes, come first. */
export function PadTable({ pads }: { pads: Pad[] }) {
  const inOrder = useMemo(() => pads.toSorted((a, b) => compareNames(a.number, b.number)), [pads]);
  return (
    <div className="lb-table">
      <table className="ui-table" aria-label="Pads">
        <thead>
          <tr>
            <th>Number</th>
            <th>Kind</th>
          </tr>
        </thead>
        <tbody>
          {inOrder.map(({ number, kind }, index) => (
            <tr key={index}>
              <td>{number}</td>
              <td>{kind}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
