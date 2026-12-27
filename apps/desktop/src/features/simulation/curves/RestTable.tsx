import { useMemo } from "react";

import type { Curve, NetName, Recorded } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { formatQuantity } from "../../../shared/units/quantity";
import { type Explain, Reason, TakeAway } from "./CurveTable";
import { keyOf, nameOf, type Picked } from "./lines";

interface RestTableProps {
  /** Above the values. */
  heading: string;
  values: Curve[];
  /** Those of the run before. Nothing when it is not shown. */
  before: Curve[] | undefined;
  /** What the user clicked in the schematic. It comes first. */
  picked: Picked[];
  /** Those of them that have no value, and why, by their keys. */
  absent: Picked[];
  missing: Map<string, string>;
  /** Nets that nothing holds at a voltage. */
  held: NetName[];
  onTakeAway(of: Recorded): void;
  explain: Explain | undefined;
}

/** All voltages and currents of a circuit in which nothing changes any more. */
export function RestTable(props: RestTableProps) {
  const { heading, values, before, picked, absent, missing, held, onTakeAway, explain } = props;
  const chosen = useMemo(() => new Set(picked.map(keyOf)), [picked]);
  const sorted = useMemo(() => {
    const isLast = (curve: Curve) => Number(!chosen.has(keyOf(curve)));
    return values.toSorted((a, b) => isLast(a) - isLast(b) || compareNames(nameOf(a), nameOf(b)));
  }, [values, chosen]);
  const old = useMemo(() => new Map(before?.map((curve) => [keyOf(curve), inWords(curve)])), [before]);
  return (
    <table className="ui-table sm-values" aria-label="Voltages and currents at rest">
      <thead>
        <tr>
          <th>Net or pin</th>
          <th className="ui-number">{heading}</th>
          {before && <th className="ui-number">Before</th>}
        </tr>
      </thead>
      <tbody>
        {absent.map((of) => (
          <tr key={keyOf(of)} className="sm-chosen">
            <td colSpan={before ? 2 : 1}>
              {nameOf(of)}
              <Reason {...{ of, held, missing, explain }} />
            </td>
            <td className="ui-number">
              <TakeAway of={of} onTakeAway={onTakeAway} />
            </td>
          </tr>
        ))}
        {sorted.map((curve) => (
          <tr key={keyOf(curve)} className={chosen.has(keyOf(curve)) ? "sm-chosen" : undefined}>
            <td>
              {nameOf(curve)}
              <Reason of={curve} {...{ held, missing, explain }} />
            </td>
            <td className="ui-number">{inWords(curve)}</td>
            {before && <td className="ui-number sm-old">{old.get(keyOf(curve))}</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

const inWords = (curve: Curve): string => ("value" in curve ? formatQuantity(curve.value, curve.unit) : "");
