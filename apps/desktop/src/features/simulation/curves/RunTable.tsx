import { useMemo } from "react";

import { courseOf, type CurveTableProps, Reason, TakeAway, writersOf } from "./CurveTable";
import { groupedBy, keyOf, nameOf, type Picked, valueAt } from "./lines";
import { MOST_PICKED } from "./picks";
import { placeInWords } from "./place";
import type { ShownRun } from "./runs";
import type { Several } from "./useSeveral";

const colorFor = ({ color }: Picked): string => `var(--curve-${color + 1})`;
const cellOf = (of: Picked, run: number | undefined): string => `${run} ${keyOf(of)}`;

/** Which line belongs to which run, and their values where the user points. */
export function RunTable(props: Omit<CurveTableProps, "before"> & { several: Several }) {
  const { several, picked, lines, missing, held, axis, view, width, pointer, onTakeAway, explain } = props;
  const { name, runs, chosen, clicked, onHover, onClick } = several;
  const writers = useMemo(() => writersOf(lines, view, axis), [lines, view, axis]);
  const cells = useMemo(() => groupedBy(lines, ({ of, run }) => cellOf(of, run?.run)), [lines]);
  const drawn = useMemo(() => {
    const known = new Set(lines.map(({ of }) => keyOf(of)));
    return picked.filter((of) => known.has(keyOf(of)));
  }, [picked, lines]);
  const doubtful = picked.filter((of) => !drawn.includes(of) || ("net" in of && held.includes(of.net)));
  // With several nets, the color of one would not say more than the others'.
  const color = drawn.length === 1 && drawn[0] ? colorFor(drawn[0]) : "var(--text-muted)";

  const valuesIn = (of: Picked, { run }: ShownRun) =>
    cells.get(cellOf(of, run))?.map((line) => {
      const value = pointer === undefined ? undefined : valueAt(line, pointer, axis);
      return <div key={line.unit}>{value !== undefined && writers.get(courseOf(line))?.(value)}</div>;
    });
  const hasCurves = ({ run }: ShownRun) => drawn.some((of) => cells.has(cellOf(of, run)));

  return (
    <>
      {drawn.length > 0 && (
        <div className="sm-runs">
          <table className="ui-table sm-values" aria-label="Curves">
            <thead>
              <tr>
                <th>
                  {name}
                  {pointer !== undefined && ` at ${placeInWords(pointer, axis, view, width)}`}
                </th>
                {drawn.map((of) => (
                  <th key={keyOf(of)} className="ui-number" style={{ borderTopColor: colorFor(of) }}>
                    <span>{nameOf(of)}</span>
                    <TakeAway of={of} onTakeAway={onTakeAway} />
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {runs.map((run) => (
                <tr
                  key={run.run}
                  className={run.run === chosen ? "sm-chosen" : undefined}
                  onPointerEnter={() => onHover(run.run)}
                  onPointerLeave={() => onHover(undefined)}
                >
                  <td className="sm-curve">
                    <span className="sm-key" style={{ background: color, opacity: run.strength }} />
                    <button type="button" aria-pressed={run.run === clicked} onClick={() => onClick(run.run)}>
                      {run.name}
                    </button>
                    {run.note && <p className="sm-reason">{run.note}</p>}
                  </td>
                  {hasCurves(run) ? (
                    drawn.map((of) => (
                      <td key={keyOf(of)} className="ui-number">
                        {valuesIn(of, run)}
                      </td>
                    ))
                  ) : (
                    <td className="ui-number sm-old" colSpan={drawn.length}>
                      {run.hasFailed ? "Failed" : "No curves"}
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {doubtful.map((of) => (
        <div key={keyOf(of)} className="sm-doubtful">
          <div>
            {nameOf(of)}
            <Reason {...{ of, held, missing, explain }} />
          </div>
          {!drawn.includes(of) && <TakeAway of={of} onTakeAway={onTakeAway} />}
        </div>
      ))}
      {picked.length === MOST_PICKED && <p className="sm-note">More curves than these could not be told apart.</p>}
    </>
  );
}
