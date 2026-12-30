import { useEffect, useMemo, useSyncExternalStore } from "react";

import type { ShownModel } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import type { ViewportController } from "../ViewportController";

export const AXES = ["x", "y", "z"] as const;
type Axis = (typeof AXES)[number];

interface Setting {
  isOn: boolean;
  axis: Axis;
  /** Where the model is cut across an axis, in millimetres, once it was cut there. */
  places: Partial<Record<Axis, number>>;
  /** Whether the side is taken away that is shown at first. */
  isFlipped: boolean;
}

export interface SectionView {
  isOn: boolean;
  /** Whether there is anything to cut. */
  isPossible: boolean;
  axis: Axis;
  /** The cut can be moved in steps from one end of the model to the other. In millimetres, like the rest. */
  at: number;
  ends: [number, number];
  step: number;
  switchTo(isOn: boolean): void;
  turnTo(axis: Axis): void;
  moveTo(at: number): void;
  flip(): void;
}

const AT_FIRST: Setting = { isOn: false, axis: "x", places: {}, isFlipped: false };

const kept = createDocumentMemory<Setting>();

/** In millimetres. Smaller models are cut in these steps as well. */
const SMALLEST_STEP = 0.001;

/** Round numbers from just before the model to just behind it, at least 200 of them. */
function stepsAlong(axis: Axis, extent: Float64Array | undefined): Pick<SectionView, "ends" | "step"> & { middle: number } {
  const index = AXES.indexOf(axis);
  const [start, end] = [extent?.[index] ?? 0, extent?.[index + 3] ?? 0];
  const step = Math.max(10 ** Math.floor(Math.log10((end - start) / 200)), SMALLEST_STEP);
  const rounded = (round: (value: number) => number, value: number) => Number((round(value / step) * step).toFixed(3));
  return {
    ends: [rounded(Math.floor, start), rounded(Math.ceil, end)],
    step,
    middle: rounded(Math.round, (start + end) / 2),
  };
}

/**
 * The normal of the cut and its distance from the origin. At first, the side goes that the isometric view looks at: the
 * right, the front or the top.
 */
function planeAcross(axis: Axis, at: number, isFlipped: boolean): Float32Array {
  const side = (axis === "y") === isFlipped ? 1 : -1;
  const plane = new Float32Array(4);
  plane[AXES.indexOf(axis)] = side;
  plane[3] = side * at;
  return plane;
}

const never = () => () => undefined;

/** How a pane cuts its model open. */
export function useSectionView(controller: ViewportController | undefined, model: ShownModel | null): SectionView {
  const extent = useSyncExternalStore(controller?.onCamera ?? never, () => controller?.getExtent());
  const document = model?.id ?? "";
  const setting = kept.useValue(document) ?? AT_FIRST;
  const keep = kept.useSet();
  const { isOn, axis, places, isFlipped } = setting;
  const { ends, step, middle } = stepsAlong(axis, extent);
  const at = places[axis] ?? middle;
  const isPossible = extent !== undefined;
  const plane = useMemo(
    () => (isOn && isPossible ? planeAcross(axis, at, isFlipped) : undefined),
    [isOn, isPossible, axis, at, isFlipped],
  );
  useEffect(() => controller?.cut(plane), [controller, plane]);
  /** Holds on to the place, so that the cut does not wander off with the middle of a model that changes. */
  const cut = (across: Axis, change: Partial<Setting> = {}) => {
    const place = places[across] ?? stepsAlong(across, extent).middle;
    keep(document, { ...setting, ...change, axis: across, places: { ...places, [across]: place } });
  };
  return {
    isOn,
    isPossible,
    axis,
    at,
    ends,
    step,
    switchTo: (next) => (next ? cut(axis, { isOn: true }) : keep(document, { ...setting, isOn: false })),
    turnTo: (next) => cut(next),
    moveTo: (next) => keep(document, { ...setting, places: { ...places, [axis]: next } }),
    flip: () => keep(document, { ...setting, isFlipped: !isFlipped }),
  };
}
