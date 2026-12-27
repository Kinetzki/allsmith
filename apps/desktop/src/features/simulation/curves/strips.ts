import type { Unit } from "../../../shared/contract";
import { heightOf, type Line, valueAt } from "./lines";
import { type Axis, type Range, type Scale, scaleOf } from "./range";
import { type Tick, ticksOf } from "./ticks";

/** One picture of several that lie above each other over the same axis. Everything in it has the same unit. */
export interface Strip {
  unit: Unit;
  top: number;
  height: number;
  /** Counted from the top of the strip. */
  y: Scale;
  ticks: Tick[];
  lines: Line[];
  before: Line[];
}

const FROM_TOP_TO_BOTTOM: Unit[] = ["V", "A", "dB", "°"];
const GAP = 12;
/** So much room a number needs beside the axis. */
const PER_TICK = 32;

interface Shown {
  lines: Line[];
  before: Line[];
  axis: Axis;
  view: Range;
  height: number;
}

/** A strip for voltages and one for currents, or one for the gain and one for the angle, as far as there are any. */
export function stripsOf({ lines, before, axis, view, height: all }: Shown): Strip[] {
  const units = FROM_TOP_TO_BOTTOM.filter((unit) => lines.some((line) => line.unit === unit));
  const height = Math.max((all - GAP * (units.length - 1)) / units.length, 1);
  return units.map((unit, index) => {
    const own = lines.filter((line) => line.unit === unit);
    const old = before.filter((line) => line.unit === unit);
    const range = heightOf([...own, ...old], view, axis);
    return {
      unit,
      top: index * (height + GAP),
      height,
      y: scaleOf(unit, range, [height, 0]),
      ticks: ticksOf(unit, range, Math.floor(height / PER_TICK)),
      lines: own,
      before: old,
    };
  });
}

/** In pixels. */
const NEAR = 8;

/** The line that a click is meant for. It may go straight up there. */
export function lineAt(strips: Strip[], axis: Axis, x: Scale, left: number, top: number): Line | undefined {
  let [nearest, least]: [Line | undefined, number] = [undefined, NEAR];
  for (const { lines, y, top: start } of strips) {
    for (const line of lines) {
      const beside = [left - NEAR / 2, left, left + NEAR / 2].flatMap((pixel) => {
        const value = valueAt(line, x.placeAt(pixel), axis);
        return value === undefined ? [] : [start + y.pixelOf(value)];
      });
      const distance = Math.max(Math.min(...beside) - top, top - Math.max(...beside), 0);
      if (beside.length > 0 && distance < least) [nearest, least] = [line, distance];
    }
  }
  return nearest;
}
