import type { Part, StandardKind } from "../shared/contract";
import { standardPartName } from "../shared/model/screws";
import { platePart } from "./platePart";
import { refusal } from "./refusal";

const LONGEST = 1000;

/** Called like the real one, but only a plate. */
export function standardPart(kind: StandardKind, size: string, length: number | null): Part {
  if (length !== null && !(length > 0 && length <= LONGEST)) {
    throw refusal("INVALID_ARGS", `length has to be above 0 and at most ${LONGEST} mm`, { field: "length" });
  }
  const width = Number(size.slice(1));
  const material = kind === "insert" ? { name: "Brass", density: 8470 } : { name: "Steel", density: 7850 };
  return { ...platePart(standardPartName({ kind, size, length }), [width, width], length ?? width), material };
}
