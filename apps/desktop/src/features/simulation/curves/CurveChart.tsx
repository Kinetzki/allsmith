import { type ReactNode, type RefObject, useMemo, useRef, useState } from "react";

import { OVER_PICTURE } from "../../../shared/renderer/overPicture";
import { CLICK_TOLERANCE, type Pointing, useCanvasNavigation } from "../../../shared/renderer/useCanvasNavigation";
import { IconButton } from "../../../shared/ui";
import { Crosshair } from "./Crosshair";
import type { Line } from "./lines";
import { nearestTo, nextTo, placeInWords } from "./place";
import { type Axis, type Range, scaleOf } from "./range";
import { StripDrawing } from "./StripDrawing";
import { lineAt, stripsOf } from "./strips";
import { ticksOf } from "./ticks";
import { type Camera, useCamera } from "./useCamera";
import type { Size } from "./useSize";

/** Around the lines, for the numbers. */
const [LEFT, RIGHT, TOP, BOTTOM] = [68, 26, 8, 24];
/** So much room a number needs along the axis. */
const PER_TICK = 88;
const KEY_STEP = 8;

/** How many pixels there are for the lines. */
export const plotWidth = ({ width }: Size): number => Math.max(width - LEFT - RIGHT, 0);

interface CurveChartProps {
  pane: RefObject<HTMLDivElement | null>;
  size: Size;
  axis: Axis;
  /** What goes along it, such as `time` or `R1`. */
  over: string;
  /** The only ones on the axis where something was calculated, in their order. Nothing for curves without gaps. */
  places?: number[] | undefined;
  whole: Range;
  view: Range;
  onView(view: Range): void;
  lines: Line[];
  /** Those of the run before. */
  before: Line[];
  /** The run whose lines stand out. */
  chosen?: number | undefined;
  onRun?: ((run: number) => void) | undefined;
  /** The place on the axis that the user points at. */
  pointer: number | undefined;
  onPointer(place: number | undefined): void;
  /** Lies over the picture. */
  children?: ReactNode;
}

/**
 * Lines over time, frequency or what was varied. The wheel and the keys do what they do over a page. A plain drag
 * shows the part that it goes over.
 */
export function CurveChart(props: CurveChartProps) {
  const { pane, size, axis, over, places, whole, view, onView, lines, before, chosen, onRun } = props;
  const { pointer, onPointer, children } = props;
  const width = plotWidth(size);
  const height = Math.max(size.height - TOP - BOTTOM, 0);
  const x = useMemo(() => scaleOf(axis, view, [0, width]), [axis, view, width]);
  const ticks = useMemo(() => ticksOf(axis, view, Math.floor(width / PER_TICK)), [axis, view, width]);
  const strips = useMemo(() => stripsOf({ lines, before, axis, view, height }), [lines, before, axis, view, height]);
  const [part, setPart] = useState<Range>();
  const start = useRef(0);

  const camera = useCamera({ axis, view, whole, width, middle: pointer ?? x.placeAt(width / 2), onView });
  const inPlot = (left: number) => Math.min(Math.max(left - LEFT, 0), width);
  const seen = places?.filter((place) => place >= view[0] && place <= view[1]);
  const pointing: Pointing = {
    hoverAt: (left) => onPointer(seen ? nearestTo(seen, inPlot(left), x) : x.placeAt(inPlot(left))),
    clearHover: () => onPointer(undefined),
    clickAt: (left, top) => {
      const run = lineAt(strips, axis, x, inPlot(left), top - TOP)?.run;
      if (run) onRun?.(run.run);
    },
    dragging: {
      begin: (left) => {
        start.current = inPlot(left);
        onPointer(undefined);
      },
      follow: (left) => setPart([start.current, inPlot(left)]),
      end: (left) => {
        const [from, to] = [start.current, inPlot(left)];
        setPart(undefined);
        // Straight up or down there is no part to show.
        if (Math.abs(to - from) > CLICK_TOLERANCE) camera.show(from, to);
      },
      cancel: () => setPart(undefined),
    },
  };
  const step = (direction: number) => {
    if (seen) return onPointer(nextTo(seen, pointer, direction));
    const pixels = direction * KEY_STEP;
    const at = pointer === undefined ? width / 2 : x.pixelOf(pointer) + pixels;
    if (at < 0 || at > width) camera.pan(-pixels);
    onPointer(Math.min(Math.max(x.placeAt(at), whole[0]), whole[1]));
  };
  const navigation = useCanvasNavigation<"pan">(pane, useMemo(() => fromTheEdge(camera), [camera]), pointing, {
    dragOf: ({ button, shiftKey }) => (button === 0 && !shiftKey ? undefined : "pan"),
    arrowsOf: () => "pan",
    onKey: (key) => {
      const direction = { ArrowLeft: -1, ArrowRight: 1 }[key];
      if (direction) step(direction);
      return direction !== undefined;
    },
    isTaken: (key) => key === "ArrowUp" || key === "ArrowDown",
  });

  return (
    <div
      ref={pane}
      className="sm-chart"
      role="application"
      aria-label={`Curves over ${over}`}
      tabIndex={0}
      {...navigation}
      onDoubleClick={camera.fit}
    >
      {width > 0 && height > 0 && (
        <svg width={size.width} height={size.height} aria-hidden="true">
          <g transform={`translate(${LEFT} ${TOP})`}>
            {strips.map((strip) => (
              <StripDrawing
                key={strip.unit}
                {...{ strip, width, axis, view, x, ticks, chosen }}
                hasDots={places !== undefined}
              />
            ))}
            {strips.length > 0 &&
              ticks.map(({ at, label }) => (
                <text key={at} className="sm-number" x={x.pixelOf(at)} y={height + 16} textAnchor="middle">
                  {label}
                </text>
              ))}
            {pointer !== undefined && <Crosshair place={pointer} {...{ axis, x, strips, chosen }} />}
            {part && (
              <rect className="sm-part" x={Math.min(...part)} width={Math.abs(part[1] - part[0])} height={height} />
            )}
          </g>
        </svg>
      )}
      {children}
      {places && strips.length > 0 && <AxisName width={LEFT}>{over}</AxisName>}
      {pointer !== undefined && strips.length > 0 && (
        <p className="sm-place" style={{ left: `clamp(48px, ${LEFT + x.pixelOf(pointer)}px, 100% - 48px)` }}>
          {placeInWords(pointer, axis, view, width)}
        </p>
      )}
      {view !== whole && (
        <div className="cv-controls sm-controls" {...OVER_PICTURE}>
          <IconButton
            icon="fit"
            label={axis === "s" ? "Show the whole time" : axis === "Hz" ? "Show all frequencies" : "Show all values"}
            shortcut="Home"
            onClick={camera.fit}
          />
        </div>
      )}
    </div>
  );
}

/** Beside the numbers of what was varied. The name of a source can be long. */
export const AxisName = ({ width, children }: { width: number; children: string }) => (
  <p className="sm-axis-name" style={{ width }} title={children}>
    {children}
  </p>
);

/** Pointer and wheel count from the edge of the picture, where the numbers are. */
const fromTheEdge = ({ zoom, pan, fit }: Camera) => ({
  zoom: (factor: number, x?: number) => zoom(factor, x === undefined ? undefined : x - LEFT),
  pan,
  fit,
});
