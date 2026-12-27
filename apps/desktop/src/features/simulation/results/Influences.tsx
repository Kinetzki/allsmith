import type { Influence, Unit } from "../../../shared/contract";
import { formatQuantity } from "../../../shared/units/quantity";

/** Nobody needs to know them more exactly than that. */
const DIGITS = 3;

/** Which parts move a measurement most when they go to the upper end of their tolerance. */
export function Influences({ influences, unit }: { influences: Influence[]; unit: Unit }) {
  const largest = Math.max(...influences.map(({ change }) => Math.abs(change)));
  return (
    <table className="ui-table sm-influences" aria-label="What moves it most">
      <thead>
        <tr>
          <th colSpan={2}>What moves it most</th>
          <th className="ui-number">At its upper end</th>
        </tr>
      </thead>
      <tbody>
        {influences.map(({ part, change }) => {
          const share = (Math.abs(change) / largest) * 50;
          return (
            <tr key={part}>
              <td>{part}</td>
              <td className="sm-bars">
                <span style={{ left: `${change < 0 ? 50 - share : 50}%`, width: `${share}%` }} />
              </td>
              <td className="ui-number">
                {change > 0 && "+"}
                {formatQuantity(change, unit, DIGITS)}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
