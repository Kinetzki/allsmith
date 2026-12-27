import { type ReactNode, useMemo } from "react";

import type { NetName, Recorded } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { IconButton } from "../../../shared/ui";
import { alike } from "../../../shared/units/quantity";
import { extremesOf, groupedBy, isSilent, keyOf, type Line, nameOf, noiseIn, type Picked, valueAt } from "./lines";
import { MOST_PICKED } from "./picks";
import { placeInWords } from "./place";
import type { Axis, Range } from "./range";

export interface CurveTableProps {
  picked: Picked[];
  lines: Line[];
  /** Those of the run before. Nothing when it is not shown. */
  before: Line[] | undefined;
  /** Why there is no curve, by its key. */
  missing: Map<string, string>;
  /** Nets that nothing holds at a voltage. */
  held: NetName[];
  axis: Axis;
  view: Range;
  width: number;
  pointer: number | undefined;
  onTakeAway(of: Recorded): void;
  explain: Explain | undefined;
}

/** Takes the place of the reason why something has no curve, if there is more to say about it. */
export type Explain = (of: Recorded) => ReactNode;

/** Whose curve is which, and their values where the user points. */
export function CurveTable(props: CurveTableProps) {
  const { picked, lines, before, missing, held, axis, view, width, pointer, onTakeAway, explain } = props;
  const writers = useMemo(() => writersOf([...(before ?? []), ...lines], view, axis), [before, lines, view, axis]);
  const valuesOf = (of: Picked, all: Line[]) =>
    all
      .filter((line) => keyOf(line.of) === keyOf(of))
      .map((line) => {
        const value = pointer === undefined ? undefined : valueAt(line, pointer, axis);
        return <div key={line.unit}>{value !== undefined && writers.get(courseOf(line))?.(value)}</div>;
      });
  return (
    <>
      <table className="ui-table sm-values" aria-label="Curves">
        <thead>
          <tr>
            <th>Curve</th>
            <th className="ui-number">{pointer === undefined ? "Value" : placeInWords(pointer, axis, view, width)}</th>
            {before && <th className="ui-number">Before</th>}
            <td className="sm-away" />
          </tr>
        </thead>
        <tbody>
          {picked.map((of) => (
            <tr key={keyOf(of)}>
              <td className="sm-curve">
                <span className="sm-key" style={{ background: `var(--curve-${of.color + 1})` }} />
                {nameOf(of)}
                <Reason {...{ of, held, missing, explain }} />
              </td>
              <td className="ui-number">{valuesOf(of, lines)}</td>
              {before && <td className="ui-number sm-old">{valuesOf(of, before)}</td>}
              <td className="sm-away">
                <TakeAway of={of} onTakeAway={onTakeAway} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {picked.length === MOST_PICKED && <p className="sm-note">More curves than these could not be told apart.</p>}
    </>
  );
}

export const TakeAway = ({ of, onTakeAway }: { of: Picked } & Pick<CurveTableProps, "onTakeAway">) => (
  <IconButton icon="close" label={`Take ${nameOf(of)} away`} onClick={() => onTakeAway(of)} />
);

type ReasonProps = { of: Recorded } & Pick<CurveTableProps, "held" | "missing" | "explain">;

/** Why there is nothing to see of it, or why that means nothing. */
export function Reason({ of, held, missing, explain }: ReasonProps) {
  const reason = missing.get(keyOf(of));
  if (reason !== undefined) return explain?.(of) || <p className="sm-reason">{sentence(reason)}</p>;
  const isHeld = "net" in of && held.includes(of.net);
  return isHeld && <p className="sm-reason">Nothing holds this net at a voltage.</p>;
}

/** Whose line it is, in all runs. */
export const courseOf = ({ unit, of }: Line): string => `${unit} ${keyOf(of)}`;

/** Differences so small, compared with the largest value of a curve, can be told apart. */
const EXACTNESS = 1e-4;

type Writer = (value: number) => string;

/** One for each net or pin, so that its values keep their decimals and prefix, wherever the pointer is. */
export const writersOf = (lines: Line[], view: Range, axis: Axis): Map<string, Writer> =>
  new Map(
    [...groupedBy(lines, courseOf)].map(([course, all]) => {
      const { unit } = all[0] as Line;
      const largest = Math.max(...(extremesOf(all, view, axis) ?? [1]).map(Math.abs));
      const write = alike(largest, Math.max(largest * EXACTNESS, noiseIn(unit)), unit);
      return [course, (value) => (isSilent(unit, value) ? "No signal" : write(value))];
    }),
  );
