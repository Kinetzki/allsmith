import { useState } from "react";

import type { BoardTool as Wish, DisplayUnits, NetName } from "../../../shared/contract";
import { Select } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { formatLengthWithUnit } from "../../../shared/units/length";
import { type FormProps, OptionalLength, type Typed, WishForm } from "../work/WishForm";
import { padAmong, shieldsFor, toJoin, tracksAmong } from "./chosen";

const ACTION = "Add vias";

interface DistanceProps {
  units: DisplayUnits;
  value: Typed;
  onChange(next: Typed): void;
  /** In millimetres, what the app takes when nothing is typed. */
  usual: number;
  hint?: string;
}

const Distance = ({ units, usual, hint = "From middle to middle.", ...rest }: DistanceProps) => (
  <OptionalLength label="Distance" units={units} without={formatLengthWithUnit(usual, units)} hint={hint} {...rest} />
);

/** Rows of vias between the areas of a net. */
export function StitchForm({ open, selected }: FormProps) {
  const [spacing, setSpacing] = useState<Typed>(null);
  const joined = toJoin(open, selected);
  const wish: Wish | undefined = joined && spacing !== undefined ? { type: "stitch", ...joined, spacing } : undefined;
  const about = joined
    ? `They join ${joined.area === null ? "all copper areas" : "this copper area"} of ${joined.net} with those on other layers.`
    : "Select a net or one of its copper areas.";
  return (
    <WishForm open={open} title="Stitch with vias" wish={wish} action={ACTION} about={about}>
      <Distance
        units={open.project.units}
        usual={3}
        value={spacing}
        onChange={setSpacing}
        hint="From middle to middle. Wide vias stand further apart."
      />
    </WishForm>
  );
}

/** Rows of vias on both sides of tracks, which shield them. */
export function LineForm({ open, selected }: FormProps) {
  const [spacing, setSpacing] = useState<Typed>(null);
  const [chosen, setChosen] = useState<NetName>();
  const tracks = tracksAmong(open, selected);
  const nets = shieldsFor(open.board, tracks);
  const net = nets.find((one) => one === chosen) ?? nets[0];
  const wish: Wish | undefined =
    net !== undefined && spacing !== undefined && tracks.length > 0
      ? { type: "line_with_vias", net, tracks: tracks.map(({ id }) => `track:${id}`), spacing }
      : undefined;
  const about = () => {
    if (tracks.length === 0) return "Select the tracks that vias are to line.";
    if (net === undefined) return "No other net has copper areas on two layers that the vias could join.";
    return `${countsInWords([[tracks.length, "track"]])} selected. The vias stand on both sides.`;
  };
  return (
    <WishForm open={open} title="Line tracks with vias" wish={wish} action={ACTION} about={about()}>
      {net !== undefined && (
        <Select
          label="Net of the vias"
          value={net}
          options={nets.map((value) => ({ value, label: value }))}
          onChange={(next) => setChosen(next)}
        />
      )}
      <Distance units={open.project.units} usual={2} value={spacing} onChange={setSpacing} />
    </WishForm>
  );
}

/** Vias that lead the heat of a pad to the other layers. */
export function HeatForm({ open, selected }: FormProps) {
  const [spacing, setSpacing] = useState<Typed>(null);
  const pad = padAmong(open, selected);
  const wish: Wish | undefined = pad && spacing !== undefined ? { type: "heat_vias", pad: pad.item, spacing } : undefined;
  const about = pad ? `They lead the heat of ${pad.name} to the other layers.` : "Select one pad.";
  return (
    <WishForm open={open} title="Set vias under a pad" wish={wish} action={ACTION} about={about}>
      <Distance units={open.project.units} usual={1} value={spacing} onChange={setSpacing} />
    </WishForm>
  );
}
