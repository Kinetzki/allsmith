import { memo, useMemo } from "react";

import { labelsOf } from "./labels";
import { type Line, lineKey, lineName, pathOf } from "./lines";
import type { Axis, Range, Scale } from "./range";
import type { Strip } from "./strips";
import type { Tick } from "./ticks";

interface StripDrawingProps {
  strip: Strip;
  width: number;
  axis: Axis;
  view: Range;
  x: Scale;
  ticks: Tick[];
  /** The run whose lines stand out. */
  chosen: number | undefined;
  /** For lines with few points, between which nothing was calculated. */
  hasDots: boolean;
}

/** In the middle of a pixel, where a thin line is sharp. */
export const sharp = (pixel: number): number => Math.floor(pixel) + 0.5;

export const colorOf = ({ of }: Line): string => `var(--curve-${of.color + 1})`;

/** Of all others while one run stands out. */
const BEHIND = 0.25;

/** Knows nothing of the pointer, which moves far more often than the lines do. */
export const StripDrawing = memo(function StripDrawing(props: StripDrawingProps) {
  const { strip, width, axis, view, x, ticks, chosen, hasDots } = props;
  const { top, height, y, ticks: numbers, lines, before } = strip;
  const labels = useMemo(
    () => labelsOf({ lines, axis, x, y, width, height, chosen }),
    [lines, axis, x, y, width, height, chosen],
  );
  const isChosen = ({ run }: Line) => run !== undefined && run.run === chosen;
  const strengthOf = ({ run }: Line) => (chosen === undefined || run?.run === chosen ? (run?.strength ?? 1) : BEHIND);
  return (
    <g transform={`translate(0 ${top})`}>
      <Ground {...{ width, height, x, ticks, y, numbers }} />
      <svg width={width} height={height}>
        {before.map((line) => (
          <path key={lineKey(line)} className="sm-line sm-before" d={pathOf(line, view, x, y)}>
            <title>{lineName(line)} in the run before</title>
          </path>
        ))}
        {lines.toSorted((a, b) => Number(isChosen(a)) - Number(isChosen(b))).map((line) => (
          <LineDrawing
            key={lineKey(line)}
            {...{ line, view, x, y }}
            strength={strengthOf(line)}
            isChosen={isChosen(line)}
          />
        ))}
        {hasDots && lines.map((line) => <Dots key={lineKey(line)} {...{ line, x, y }} />)}
      </svg>
      {labels.map((label) => (
        <text key={label.key} className="sm-name" x={label.x} y={label.y} dy="0.32em" textAnchor="middle">
          {label.text}
        </text>
      ))}
    </g>
  );
});

interface GroundProps {
  width: number;
  height: number;
  x: Scale;
  ticks: Tick[];
  y: Scale;
  /** Beside it. */
  numbers: Tick[];
}

/** What lines are drawn on. */
export const Ground = ({ width, height, x, ticks, y, numbers }: GroundProps) => (
  <>
    <rect className="sm-ground" width={width} height={height} />
    {ticks.map(({ at }) => (
      <line key={at} className="sm-grid" x1={sharp(x.pixelOf(at))} x2={sharp(x.pixelOf(at))} y2={height} />
    ))}
    {numbers.map(({ at, label }) => (
      <g key={at} transform={`translate(0 ${sharp(y.pixelOf(at))})`}>
        <line className={at === 0 ? "sm-grid sm-zero" : "sm-grid"} x2={width} />
        <text className="sm-number" x={-6} dy="0.32em" textAnchor="end">
          {label}
        </text>
      </g>
    ))}
  </>
);

interface LineDrawingProps {
  line: Line;
  view: Range;
  x: Scale;
  y: Scale;
  strength: number;
  isChosen: boolean;
}

/** Its path is long, and stays the same when another run is chosen. */
const LineDrawing = memo(function LineDrawing({ line, view, x, y, strength, isChosen }: LineDrawingProps) {
  const path = useMemo(() => pathOf(line, view, x, y), [line, view, x, y]);
  return (
    <path
      className={isChosen ? "sm-line sm-in-front" : "sm-line"}
      stroke={colorOf(line)}
      strokeOpacity={strength}
      d={path}
    >
      <title>{lineName(line)}</title>
    </path>
  );
});

const Dots = ({ line, x, y }: Pick<LineDrawingProps, "line" | "x" | "y">) =>
  line.points.map(
    ([place, value], index) =>
      Number.isNaN(value) || (
        <circle key={index} className="sm-dot" cx={x.pixelOf(place)} cy={y.pixelOf(value)} r={3} fill={colorOf(line)} />
      ),
  );
