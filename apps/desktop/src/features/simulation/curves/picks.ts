import type { Measurand, Recorded, SavedSetup, ShownCurve } from "../../../shared/contract";
import { keyOf, type Picked } from "./lines";

/** As many colors as can be told apart. */
const COLORS = [0, 1, 2, 3, 4, 5, 6, 7];
export const MOST_PICKED = COLORS.length;

/** Each in the first color that is free. There is none for more than can be told apart. */
export const picksOf = (all: Recorded[]): Picked[] => all.reduce(withPick, []);

function withPick(picked: Picked[], of: Recorded): Picked[] {
  const color = COLORS.find((free) => picked.every((one) => one.color !== free));
  return color === undefined || isPicked(picked, of) ? picked : [...picked, { ...of, color }];
}

/** Adds something, or takes it away when it is there already. */
export const toggled = (picked: Picked[], of: Recorded): Picked[] =>
  isPicked(picked, of) ? picked.filter((one) => keyOf(one) !== keyOf(of)) : withPick(picked, of);

const isPicked = (picked: Picked[], of: Recorded): boolean => picked.some((one) => keyOf(one) === keyOf(of));

/** Whose curves a test setup begins with: what it says itself, or else what it measures. */
export const beginningOf = ({ shown, setup }: SavedSetup): ShownCurve[] =>
  shown.length > 0 ? shown : setup.measurements.flatMap(({ of }) => measuredBy(of));

function measuredBy(of: Measurand): ShownCurve[] {
  if ("voltage" in of) return [of.voltage.plus, ...(of.voltage.minus ? [of.voltage.minus] : [])];
  return "current" in of ? [of] : [];
}
