import type { Curve, Recorded } from "../../../shared/contract";
import { groupedBy, keyOf, type Point } from "./lines";
import { unitOf } from "./range";
import type { SweptValues } from "./runs";
import type { AskCurves } from "./useRunCurves";

/**
 * At rest, every run gives a single value. Together they are curves over what was varied, with a gap where a run has
 * failed.
 */
export const askOverValues =
  (ask: AskCurves, { axis, places }: SweptValues): AskCurves =>
  async (job, of, _part, points) => {
    const { curves, missing } = await ask(job, of, null, points);
    const joined = [...groupedBy(curves, keyOf).values()].map((family): Curve => {
      const first = family[0] as Curve;
      const values = new Map(family.map((curve) => [curve.run, "value" in curve ? curve.value : NaN]));
      const pointAt = ({ run, value }: SweptValues["places"][number]): Point => [value, values.get(run) ?? NaN];
      return { ...recordedIn(first), unit: first.unit, points: places.map(pointAt) };
    });
    return { axis: unitOf(axis), curves: joined, missing };
  };

const recordedIn = (curve: Recorded): Recorded => ("net" in curve ? { net: curve.net } : { current: curve.current });
