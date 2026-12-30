import { useState } from "react";

import type { Along, BoardTool as Wish } from "../../../shared/contract";
import { AngleInput, Checkbox, CountInput, LengthInput, type Option, Select } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { type FormProps, OptionalLength, type Typed, WishForm } from "../work/WishForm";
import { chosenFootprints } from "./chosen";

/** All that can be told about a gap, a grid or a circle works with two components. */
const NEEDED = 2;

const ACTION = "Arrange";

/** Nothing as long as there are too few of them. */
const about = (components: string[], wish: Wish | undefined) =>
  components.length < NEEDED
    ? { wish: undefined, about: `Select ${NEEDED} components or more.` }
    : { wish, about: `${countsInWords([[components.length, "component"]])} selected.` };

const DIRECTIONS: Option<Along>[] = [
  { value: "x", label: "Across" },
  { value: "y", label: "Down" },
];

export function GapForm({ open, selected }: FormProps) {
  const components = chosenFootprints(open, selected);
  const [along, setAlong] = useState<Along>("x");
  const [gap, setGap] = useState<number | undefined>(0.5);
  const wish: Wish | undefined = gap === undefined ? undefined : { type: "spread", components, along, gap };
  return (
    <WishForm open={open} title="Spread with a gap" action={ACTION} {...about(components, wish)}>
      <Select label="Direction" value={along} options={DIRECTIONS} onChange={(next) => setAlong(next)} />
      <LengthInput label="Gap" units={open.project.units} value={gap} onChange={setGap} hint="Between their courtyards." />
    </WishForm>
  );
}

export function GridForm({ open, selected }: FormProps) {
  const { units } = open.project;
  const components = chosenFootprints(open, selected);
  const [columns, setColumns] = useState<number | undefined>(Math.ceil(Math.sqrt(components.length)));
  const [across, setAcross] = useState<Typed>(null);
  const [down, setDown] = useState<Typed>(null);
  const wish: Wish | undefined =
    columns === undefined || across === undefined || down === undefined
      ? undefined
      : { type: "grid", components, columns, across, down, at: null };
  return (
    <WishForm open={open} title="Set in a grid" action={ACTION} {...about(components, wish)}>
      <CountInput label="Columns" value={columns} onChange={setColumns} />
      <OptionalLength label="Across" units={units} value={across} onChange={setAcross} without="As close as they fit" />
      <OptionalLength
        label="Down"
        units={units}
        value={down}
        onChange={setDown}
        without="As close as they fit"
        hint="From middle to middle. The first one stays where it is."
      />
    </WishForm>
  );
}

export function CircleForm({ open, selected }: FormProps) {
  const { units } = open.project;
  const components = chosenFootprints(open, selected);
  const [radius, setRadius] = useState<Typed>(null);
  const [x, setX] = useState<Typed>(null);
  const [y, setY] = useState<Typed>(null);
  const [start, setStart] = useState<number | undefined>(0);
  const [clockwise, setClockwise] = useState(false);
  const [turn, setTurn] = useState(true);
  const isHalf = (x === null) !== (y === null);
  const isTold = radius !== undefined && x !== undefined && y !== undefined && start !== undefined && !isHalf;
  const wish: Wish | undefined = isTold
    ? { type: "circle", components, center: x === null || y === null ? null : [x, y], radius, start, clockwise, turn }
    : undefined;
  const missing = "Type both, or none.";
  return (
    <WishForm open={open} title="Set on a circle" action={ACTION} {...about(components, wish)}>
      <OptionalLength label="Radius" units={units} value={radius} onChange={setRadius} without="As small as they fit" />
      <OptionalLength
        label="Center X"
        units={units}
        value={x}
        onChange={setX}
        without="Middle of them"
        error={isHalf && x === null ? missing : undefined}
      />
      <OptionalLength
        label="Center Y"
        units={units}
        value={y}
        onChange={setY}
        without="Middle of them"
        error={isHalf && y === null ? missing : undefined}
      />
      <AngleInput label="First at" value={start} onChange={setStart} hint="0° is on the right, 90° on top." />
      <Checkbox label="Clockwise" value={clockwise} onChange={setClockwise} />
      <Checkbox label="Turn with the circle" value={turn} onChange={setTurn} />
    </WishForm>
  );
}
