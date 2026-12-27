import { useLayoutEffect, useMemo, useRef } from "react";

import { type Axis, moved, type Range, scaleOf, zoomed } from "./range";

interface Sight {
  axis: Axis;
  view: Range;
  whole: Range;
  /** Of the lines, in pixels. */
  width: number;
  /** Where the zoom goes that has no place of its own, such as that of a key. */
  middle: number;
  onView(view: Range): void;
}

export interface Camera {
  zoom(factor: number, x?: number): void;
  pan(dx: number): void;
  fit(): void;
  /** Sees what lies between two pixels. */
  show(from: number, to: number): void;
}

/** Moves the visible part. All pixels are counted from the left end of the lines. */
export function useCamera(sight: Sight): Camera {
  const latest = useRef(sight);
  useLayoutEffect(() => {
    latest.current = sight;
  });
  return useMemo(() => {
    const go = (view: Range) => {
      // The next turn of the wheel can come before this one is on the screen.
      latest.current = { ...latest.current, view };
      latest.current.onView(view);
    };
    const placeAt = (x: number) => {
      const { axis, view, width } = latest.current;
      return scaleOf(axis, view, [0, width]).placeAt(Math.min(Math.max(x, 0), width));
    };
    return {
      zoom: (factor, x) => {
        const { axis, view, whole, middle } = latest.current;
        go(zoomed(axis, view, whole, factor, x === undefined ? middle : placeAt(x)));
      },
      pan: (dx) => {
        const { axis, view, whole, width } = latest.current;
        go(moved(axis, view, whole, -dx / width));
      },
      fit: () => go(latest.current.whole),
      show: (from, to) => {
        const { axis, whole } = latest.current;
        const [start, end] = [placeAt(Math.min(from, to)), placeAt(Math.max(from, to))];
        go(zoomed(axis, [start, end], whole, 1, start));
      },
    };
  }, []);
}
