import type { DimensionKind, DimensionTolerance, Fit } from "../../../shared/contract";
import type { Option } from "../../../shared/ui";
import { optionsOf } from "./views";

/** A tolerance while it is typed. What was typed for one type stays when another one is chosen. */
export interface ToleranceDraft {
  type: "none" | DimensionTolerance["type"];
  value?: number | undefined;
  upper?: number | undefined;
  lower?: number | undefined;
  code: Fit;
}

const NAMES: Record<ToleranceDraft["type"], string> = {
  none: "None",
  both: "One value with ±",
  limits: "Two values",
  fit: "Fit",
};

const [HOLES, SHAFTS] = ["Holes", "Shafts for a hole of H7"];

export const FITS: Option<Fit>[] = [
  { value: "H7", label: "H7, the usual one", group: HOLES },
  { value: "H8", label: "H8, wider", group: HOLES },
  { value: "f7", label: "f7, turns freely", group: SHAFTS },
  { value: "g6", label: "g6, slides with hardly any play", group: SHAFTS },
  { value: "h6", label: "h6, slides by hand", group: SHAFTS },
  { value: "k6", label: "k6, needs light taps", group: SHAFTS },
  { value: "n6", label: "n6, needs firm taps", group: SHAFTS },
  { value: "p6", label: "p6, pressed in", group: SHAFTS },
  { value: "s6", label: "s6, pressed in hard", group: SHAFTS },
];

/** Fits are made for lengths and diameters. */
export const tolerancesFor = ({ type }: DimensionKind): Option<ToleranceDraft["type"]>[] =>
  optionsOf(NAMES).filter(({ value }) => value !== "fit" || (type !== "radial" && type !== "angle"));

export const draftOf = (tolerance: DimensionTolerance | undefined): ToleranceDraft => ({
  type: "none",
  code: "H7",
  ...tolerance,
});

/** Null while a value is missing. */
export function toleranceOf({ type, value, upper, lower, code }: ToleranceDraft): DimensionTolerance | undefined | null {
  switch (type) {
    case "none":
      return undefined;
    case "both":
      return value === undefined ? null : { type, value };
    case "limits":
      return upper === undefined || lower === undefined ? null : { type, upper, lower };
    case "fit":
      return { type, code };
  }
}
