import type { AreaFill, AreaJoin, AreaKind, Islands } from "../../../shared/contract";
import { CountProperty, LengthProperty, type Option, SelectProperty, type Send } from "../../../shared/ui";
import { StitchButton } from "../copper/CopperButtons";
import type { OpenBoard } from "../model/open";
import { NetButton } from "../nets/NetButton";
import { NetProperty } from "./NetProperty";

type Copper = Extract<AreaKind, { type: "copper" }>;

const JOINS: Option<AreaJoin>[] = [
  { value: "spokes", label: "With spokes" },
  { value: "solid", label: "Fully" },
  { value: "spokes_for_holes", label: "With spokes where drilled" },
  { value: "none", label: "Not at all" },
];

const ISLANDS: Option<Islands>[] = [
  { value: "remove", label: "Left out" },
  { value: "keep", label: "Kept" },
];

/** How an area is filled with copper. */
export function CopperFields({ open, kind, send }: { open: OpenBoard; kind: Copper; send: Send<Copper> }) {
  const { net, priority, fill } = kind;
  const setFill = (changed: Partial<AreaFill>) => send({ ...kind, fill: { ...fill, ...changed } });
  const length = (label: string, name: "clearance" | "min_width" | "spoke_gap" | "spoke_width") => (
    <LengthProperty
      label={label}
      units={open.project.units}
      value={fill[name]}
      send={(next) => setFill({ [name]: next })}
    />
  );
  const hasSpokes = fill.pads === "spokes" || fill.pads === "spokes_for_holes";
  return (
    <>
      <NetProperty open={open} value={net} send={(next) => send({ ...kind, net: next })} />
      <NetButton net={net} />
      {net && <StitchButton open={open} net={net} />}
      <CountProperty
        label="Priority"
        value={priority}
        hint="Where two areas overlap, the higher one gets the space."
        send={(next) => send({ ...kind, priority: next })}
      />
      {length("Distance", "clearance")}
      {length("Smallest width", "min_width")}
      <SelectProperty label="Joins pads" value={fill.pads} options={JOINS} send={(pads) => setFill({ pads })} />
      {hasSpokes && (
        <>
          {length("Gap around pads", "spoke_gap")}
          {length("Width of spokes", "spoke_width")}
        </>
      )}
      <SelectProperty
        label="Loose pieces"
        value={fill.islands}
        options={ISLANDS}
        hint="Those that lead to no pad."
        send={(islands) => setFill({ islands })}
      />
    </>
  );
}
