import { type KeyboardEvent, type ReactNode, useState } from "react";

import type { Along, BoardTool as Wish, DisplayUnits } from "../../../shared/contract";
import { useItemSelection } from "../../../shared/state/itemSelection";
import {
  AngleInput,
  Button,
  Checkbox,
  CountInput,
  ErrorNote,
  LengthInput,
  type Option,
  Select,
  useAction,
} from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { type Arranging, closeArranging } from "../editor";
import type { OpenBoard } from "../model/open";
import { work } from "../work/work";
import { chosenFootprints } from "./chosen";

/** All that can be told about a gap, a grid or a circle works with two components. */
const NEEDED = 2;

interface FormProps {
  open: OpenBoard;
  /** Those that are selected, by the names that the picture gives them. */
  components: string[];
}

const FORMS: Record<Arranging, (props: FormProps) => ReactNode> = { gap: GapForm, grid: GridForm, circle: CircleForm };

/** Asks for sizes before the selected components are arranged. It stays open, so that others can be tried. */
export function ArrangePanel({ open, way }: { open: OpenBoard; way: Arranging }) {
  const components = chosenFootprints(open, useItemSelection((state) => state.selected));
  const Form = FORMS[way];
  return <Form open={open} components={components} />;
}

const DIRECTIONS: Option<Along>[] = [
  { value: "x", label: "Across" },
  { value: "y", label: "Down" },
];

function GapForm({ open, components }: FormProps) {
  const [along, setAlong] = useState<Along>("x");
  const [gap, setGap] = useState<number | undefined>(0.5);
  const wish: Wish | undefined = gap === undefined ? undefined : { type: "spread", components, along, gap };
  return (
    <Frame title="Spread with a gap" open={open} components={components} wish={wish}>
      <Select label="Direction" value={along} options={DIRECTIONS} onChange={(next) => setAlong(next)} />
      <LengthInput label="Gap" units={open.project.units} value={gap} onChange={setGap} hint="Between their courtyards." />
    </Frame>
  );
}

function GridForm({ open, components }: FormProps) {
  const { units } = open.project;
  const [columns, setColumns] = useState<number | undefined>(Math.ceil(Math.sqrt(components.length)));
  const [across, setAcross] = useState<Typed>(null);
  const [down, setDown] = useState<Typed>(null);
  const wish: Wish | undefined =
    columns === undefined || across === undefined || down === undefined
      ? undefined
      : { type: "grid", components, columns, across, down, at: null };
  return (
    <Frame title="Set in a grid" open={open} components={components} wish={wish}>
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
    </Frame>
  );
}

function CircleForm({ open, components }: FormProps) {
  const { units } = open.project;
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
    <Frame title="Set on a circle" open={open} components={components} wish={wish}>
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
    </Frame>
  );
}

/** `null` for an empty field, and nothing for one that cannot be read. */
type Typed = number | null | undefined;

interface OptionalLengthProps {
  label: string;
  units: DisplayUnits;
  value: Typed;
  onChange(next: Typed): void;
  /** What holds as long as the field is empty. */
  without: string;
  hint?: string;
  error?: string | undefined;
}

const OptionalLength = ({ value, onChange, without, ...rest }: OptionalLengthProps) => (
  <LengthInput {...rest} value={value ?? undefined} onChange={onChange} onEmpty={() => onChange(null)} placeholder={without} />
);

interface FrameProps extends FormProps {
  title: string;
  /** Missing as long as something cannot be read. */
  wish: Wish | undefined;
  children: ReactNode;
}

function Frame({ title, open, components, wish, children }: FrameProps) {
  const { busy, failure, run } = useAction();
  const amount = components.length;
  const isReady = !busy && amount >= NEEDED && wish !== undefined;
  const closeOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    closeArranging();
  };
  return (
    <form
      className="bd-options bd-router"
      aria-label={title}
      onKeyDown={closeOnEscape}
      onSubmit={(event) => {
        event.preventDefault();
        if (isReady) void run(() => work(open, wish));
      }}
    >
      <strong>{title}</strong>
      {children}
      <p>{amount < NEEDED ? `Select ${NEEDED} components or more.` : `${countsInWords([[amount, "component"]])} selected.`}</p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="bd-choices">
        <Button type="submit" variant="primary" disabled={!isReady}>
          Arrange
        </Button>
        <Button onClick={closeArranging}>Close</Button>
      </div>
    </form>
  );
}
