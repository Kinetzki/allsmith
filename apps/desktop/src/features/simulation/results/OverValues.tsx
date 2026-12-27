import { type KeyboardEvent, type PointerEvent, useMemo, useRef } from "react";

import type { AtValue, Measured } from "../../../shared/contract";
import { formatQuantity } from "../../../shared/units/quantity";
import { AxisName } from "../curves/CurveChart";
import { heightOf, pathOf, type Trace } from "../curves/lines";
import { nearestTo, nextTo } from "../curves/place";
import { around, type Range, scaleOf } from "../curves/range";
import type { SweptValues } from "../curves/runs";
import { Ground, sharp } from "../curves/StripDrawing";
import { ticksOf } from "../curves/ticks";
import type { Several } from "../curves/useSeveral";
import { useSize } from "../curves/useSize";

const [LEFT, RIGHT, TOP, HEIGHT, BOTTOM] = [68, 14, 8, 88, 24];
/** So much room a number needs along the axis. */
const PER_TICK = 64;
/** With more dots than these, they would touch each other. */
const MOST_LARGE_DOTS = 25;

interface OverValuesProps {
  measured: Measured;
  /** Its place among the measurements. */
  place: number;
  values: AtValue[];
  several: Several;
  swept: SweptValues;
}

/** A measurement over what was varied. Where a run has brought no value, the line has a gap. */
export function OverValues({ measured, place, values, several, swept: { axis, places } }: OverValuesProps) {
  const { name, runs, chosen, onHover, onClick } = several;
  const { unit, at_least, at_most } = measured;
  const pane = useRef<HTMLDivElement>(null);
  const width = Math.max(useSize(pane).width - LEFT - RIGHT, 0);
  const trace = useMemo((): Trace => {
    const found = new Map(values.map(({ run, measured }) => [run, measured[place] ?? NaN]));
    return { unit, points: places.map(({ run, value }) => [value, found.get(run) ?? NaN]) };
  }, [values, place, unit, places]);
  const ways = places.map(({ value }) => value);
  const view = around(axis, ways);
  const limits = [...new Set([at_least, at_most])].filter((limit) => limit != null);
  const [height, near] = withLimits(heightOf([trace], view, axis), limits);
  const x = scaleOf(axis, view, [0, width]);
  const ticks = ticksOf(axis, view, Math.floor(width / PER_TICK));
  const y = scaleOf(unit, height, [HEIGHT, 0]);
  const isWithin = (value: number) => value >= (at_least ?? -Infinity) && value <= (at_most ?? Infinity);

  const at = places.find(({ run }) => run === chosen)?.value;
  const runAt = (way: number | undefined) => places.find(({ value }) => value === way)?.run;
  const runUnder = ({ clientX, currentTarget }: PointerEvent) =>
    runAt(nearestTo(ways, clientX - currentTarget.getBoundingClientRect().left - LEFT, x));
  const wordsFor = (way: number): string => {
    const run = runs.find(({ run }) => run === runAt(way));
    const value = trace.points.find(([place]) => place === way)?.[1] ?? NaN;
    if (Number.isNaN(value)) return `${run?.name}: ${run?.hasFailed ? "failed" : "no value"}`;
    return `${run?.name}: ${formatQuantity(value, unit)}`;
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const direction = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
    if (direction === undefined) return;
    event.preventDefault();
    onHover(runAt(nextTo(ways, at, direction)));
  };

  return (
    <div
      ref={pane}
      className="sm-over-values"
      style={{ height: TOP + HEIGHT + BOTTOM }}
      role="slider"
      aria-label={`${measured.name} over ${name}`}
      aria-valuemin={ways[0]}
      aria-valuemax={ways.at(-1)}
      aria-valuenow={at ?? ways[0]}
      aria-valuetext={at === undefined ? "No value chosen" : wordsFor(at)}
      tabIndex={0}
      onPointerMove={(event) => onHover(runUnder(event))}
      onPointerLeave={() => onHover(undefined)}
      onClick={() => chosen !== undefined && onClick(chosen)}
      onKeyDown={onKeyDown}
      onBlur={() => onHover(undefined)}
    >
      {width > 0 && (
        <svg width="100%" height="100%" aria-hidden="true">
          <g transform={`translate(${LEFT} ${TOP})`}>
            <Ground {...{ width, x, ticks, y }} height={HEIGHT} numbers={ticksOf(unit, height, 3)} />
            {near.map((limit) => (
              <path key={limit} className="sm-limit" d={`M0 ${sharp(y.pixelOf(limit))}H${width}`} />
            ))}
            {at !== undefined && (
              <line className="sm-at" x1={sharp(x.pixelOf(at))} x2={sharp(x.pixelOf(at))} y2={HEIGHT} />
            )}
            <path className="sm-line sm-before" d={pathOf(trace, view, x, y)} />
            {trace.points.map(
              ([way, value], index) =>
                Number.isNaN(value) || (
                  <circle
                    key={index}
                    className={isWithin(value) ? "sm-dot" : "sm-dot sm-beyond"}
                    cx={x.pixelOf(way)}
                    cy={y.pixelOf(value)}
                    r={(ways.length > MOST_LARGE_DOTS ? 2 : 3) + (way === at ? 2 : 0)}
                  />
                ),
            )}
            {ticks.map(({ at, label }) => (
              <text key={at} className="sm-number" x={x.pixelOf(at)} y={HEIGHT + 16} textAnchor="middle">
                {label}
              </text>
            ))}
          </g>
        </svg>
      )}
      <AxisName width={LEFT}>{name}</AxisName>
      {at !== undefined && (
        <p className="sm-place" style={{ left: `clamp(72px, ${LEFT + x.pixelOf(at)}px, 100% - 72px)` }}>
          {wordsFor(at)}
        </p>
      )}
    </div>
  );
}

/** The limits that are so near that the values still take a third of the height or more, and the height with them. */
function withLimits([from, to]: Range, limits: number[]): [height: Range, near: number[]] {
  const room = to - from;
  const near = limits.filter((limit) => limit > from - 0.9 * room && limit < to + 0.9 * room);
  const beyond = near.flatMap((limit) => [limit - 0.1 * room, limit + 0.1 * room]);
  return [[Math.min(from, ...beyond), Math.max(to, ...beyond)], near];
}
