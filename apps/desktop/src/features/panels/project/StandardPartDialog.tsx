import { useState } from "react";

import { type DisplayUnits, screws, type StandardKind } from "../../../shared/contract";
import { failedPath, fieldReason } from "../../../shared/ipc/failure";
import { addStandardPart } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";
import { Button, Dialog, ErrorNote, LengthInput, Select, useAction } from "../../../shared/ui";
import { withUnit } from "../../../shared/units/length";

const OWN = "own";
const KINDS = screws.parts.map(({ kind, title, norm }) => ({ value: kind, label: norm ? `${title} (${norm})` : title }));

interface Wish {
  kind: StandardKind;
  /** Whether or not the kind is made in it. */
  size: string;
  /** Whether or not it is a usual one for the size. */
  length: number;
  isOwnLength: boolean;
  ownLength: number | undefined;
}

/** Every kind is made in this size. */
const FIRST: Wish = { kind: "cap_screw", size: "M3", length: 10, isOwnLength: false, ownLength: undefined };

const nearest = (lengths: number[], wanted: number): number | undefined =>
  lengths.toSorted((a, b) => Math.abs(a - wanted) - Math.abs(b - wanted))[0];

/** Asks for a screw or for what belongs to one, and opens it as a part. */
export function StandardPartDialog({ units, onClose }: { units: DisplayUnits; onClose(): void }) {
  const [wish, setWish] = useState(FIRST);
  const { busy, failure, run, clear } = useAction();
  const change = (next: Partial<Wish>) => {
    setWish((previous) => ({ ...previous, ...next }));
    clear();
  };

  const { kind, isOwnLength, ownLength } = wish;
  const sizes = screws.parts.find((part) => part.kind === kind)?.sizes ?? [];
  const made = sizes.find(({ size }) => size === wish.size) ?? sizes.find(({ size }) => size === FIRST.size);
  const { size, lengths } = made ?? { size: "", lengths: [] };
  const usualLength = nearest(lengths, wish.length);
  const hasLength = usualLength !== undefined;
  const length = !hasLength ? null : isOwnLength ? ownLength : usualLength;
  const isLengthRefused = failure !== null && isOwnLength && failedPath(failure)[0] === "length";

  const add = () =>
    run(async () => {
      if (length === undefined) return;
      const { part } = await addStandardPart(kind, size, length);
      onClose();
      openDocument({ type: "part", id: part });
    });

  return (
    <Dialog
      title="Standard part"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || length === undefined} onClick={() => void add()}>
            Add the part
          </Button>
        </>
      }
    >
      <Select label="Kind" value={kind} options={KINDS} onChange={(next) => change({ kind: next })} />
      <Select
        label="Size"
        value={size}
        options={sizes.map((one) => ({ value: one.size, label: one.size }))}
        onChange={(next) => change({ size: next })}
      />
      {hasLength && (
        <Select
          label="Length"
          value={isOwnLength ? OWN : String(usualLength)}
          options={[
            // Screws are called by their millimetres, also where a project has inches.
            ...lengths.map((mm) => ({ value: String(mm), label: withUnit(String(mm), "mm") })),
            { value: OWN, label: "Own length" },
          ]}
          onChange={(next) =>
            change(next === OWN ? { isOwnLength: true, ownLength: usualLength } : { isOwnLength: false, length: Number(next) })
          }
        />
      )}
      {hasLength && isOwnLength && (
        <LengthInput
          label="Own length"
          units={units}
          value={ownLength}
          error={isLengthRefused ? fieldReason(failure) : undefined}
          onChange={(next) => change({ ownLength: next })}
        />
      )}
      <p>Threads are not modelled. If the project has the same part already, that one is opened.</p>
      {failure && !isLengthRefused && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}
