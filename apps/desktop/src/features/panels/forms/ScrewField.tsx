import { useState } from "react";

import type { HoleDepth, HoleStyle, ScrewFit } from "../../../shared/contract";
import { hasDepthOf, hasFit, holeFor, type HoleNumbers, recognized, screwSizes, stillFor } from "../../../shared/model/screws";
import { type Option, Select } from "../../../shared/ui";
import { type HoleFieldProps, HoleStyleField } from "./HoleFields";

const OWN = "own";
const SIZES = [{ value: OWN, label: "Own size" }, ...screwSizes.map((size) => ({ value: size, label: size }))];
const FITS: Option<ScrewFit>[] = [
  { value: "fine", label: "Fine" },
  { value: "medium", label: "Medium" },
  { value: "coarse", label: "Coarse" },
  { value: "thread", label: "To cut a thread" },
  { value: "insert", label: "For an insert" },
];

/** For the user to fill in. */
const HEADS: Record<HoleStyle["type"], HoleStyle> = {
  simple: { type: "simple" },
  counterbore: { type: "counterbore", diameter: Number.NaN, depth: Number.NaN },
  countersink: { type: "countersink", diameter: Number.NaN, angle: 90 },
};

interface Chosen {
  size: string;
  fit: ScrewFit;
  /** The one that the hole had before it got that for an insert. */
  depth: HoleDepth | undefined;
}

interface ScrewFieldProps extends Omit<HoleFieldProps<HoleStyle>, "value"> {
  hole: HoleNumbers;
  /** Fills in several fields of the form at once. */
  onFill(values: Partial<HoleNumbers>): void;
}

/** Fills in the numbers for a screw, and shows which one they are for. The step itself does not remember it. */
export function ScrewField({ hole, onFill, onChange, ...common }: ScrewFieldProps) {
  const [chosen, setChosen] = useState<Chosen>();
  const [isOwn, setOwn] = useState(false);
  const known = isOwn ? undefined : ((chosen && stillFor(chosen.size, chosen.fit, hole)) ?? recognized(hole));

  const take = (size: string, fit: ScrewFit) => {
    const next = holeFor(size, fit, hole.style.type) ?? holeFor(size, fit, "simple") ?? holeFor(size, "medium", "simple");
    if (!next) return;
    const { diameter, style, thread } = next;
    const isDeepForInsert = known !== undefined && hasDepthOf(known, hole);
    const before = isDeepForInsert ? chosen?.depth : hole.depth;
    const depth: HoleDepth | undefined =
      next.depth !== null ? { type: "blind", depth: next.depth } : isDeepForInsert ? before : undefined;
    setOwn(false);
    setChosen({ size, fit: next.fit, depth: before });
    onFill({ diameter, style, thread, ...(depth && { depth }) });
  };

  const takeHead = (head: HoleStyle["type"]) => {
    const next = known && holeFor(known.size, known.fit, head);
    if (next) onFill({ style: next.style });
    else onChange(HEADS[head]);
  };

  return (
    <>
      <Select
        label="Screw"
        value={known?.size ?? OWN}
        options={SIZES}
        onChange={(size) => (size === OWN ? setOwn(true) : take(size, known?.fit ?? "medium"))}
      />
      {known && (
        <Select
          label="Fit"
          value={known.fit}
          options={FITS.filter(({ value }) => hasFit(known.size, value))}
          onChange={(fit) => take(known.size, fit)}
        />
      )}
      <HoleStyleField {...common} value={hole.style} onChange={onChange} onChoose={takeHead} />
    </>
  );
}
