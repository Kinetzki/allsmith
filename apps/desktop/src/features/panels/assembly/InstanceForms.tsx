import { useState } from "react";

import type { Assembly, AssemblyState, Instance, Project, Transform } from "../../../shared/contract";
import { instanceName } from "../../../shared/model/lookup";
import { newInstance } from "../../../shared/model/members";
import { itemsOf } from "../../../shared/model/projectItems";
import { apply } from "../../../shared/state/session";
import { endTask, finishTask, workspace } from "../../../shared/state/workspace";
import { AngleInput, Button, Checkbox, ErrorNote, LengthInput, Section, Select, useAction } from "../../../shared/ui";
import { isPositionedByJoint } from "./positioning";
import { toQuaternion, type Turns, toTurns } from "./rotation";

const AXES = ["X", "Y", "Z"] as const;

/** Adds one more occurrence of a part or board. The first one stays in place, so others can join it. */
export function InsertForm({ project, assembly, type }: { project: Project; assembly: Assembly; type: "part" | "board" }) {
  const items = itemsOf(project, type);
  const [chosen, choose] = useState(items[0]?.id ?? "");
  const [grounded, setGrounded] = useState(assembly.instances.length === 0);
  const { busy, failure, run } = useAction();
  const insert = () =>
    run(async () => {
      const { task } = workspace.get();
      const instance = newInstance(type === "part" ? { part: chosen } : { board: chosen }, grounded);
      await apply([{ type: "add_instance", assembly: assembly.id, instance }]);
      finishTask(task);
    });
  return (
    <Section title={`Insert ${type}`}>
      <form
        className="pn-form"
        onSubmit={(event) => {
          event.preventDefault();
          void insert();
        }}
      >
        <Select
          label={type === "part" ? "Part" : "Board"}
          value={chosen}
          options={items.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={choose}
        />
        <Checkbox label="Fixed in place" value={grounded} onChange={setGrounded} />
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="pn-buttons">
          <Button type="submit" variant="primary" disabled={busy || chosen === ""}>
            Insert
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}

interface PlacementFormProps {
  project: Project;
  assembly: Assembly;
  state: AssemblyState | undefined;
  instance: Instance;
}

type Numbers = [number | undefined, number | undefined, number | undefined];
/** What the user entered, by axis. The other axes follow the model, which can change meanwhile. */
type Touched = Record<number, number | undefined>;

const lay = (touched: Touched, values: Turns) =>
  values.map((value, axis) => (axis in touched ? touched[axis] : value)) as Numbers;

export function PlacementForm({ project, assembly, state, instance }: PlacementFormProps) {
  const placement = state?.placements[instance.id] ?? instance.placement;
  const [moved, setMoved] = useState<Touched>({});
  const [turned, setTurned] = useState<Touched>({});
  const [isGrounded, setGrounded] = useState<boolean>();
  const { busy, failure, run } = useAction();
  const position = lay(moved, placement.translation);
  const turns = lay(turned, toTurns(placement.rotation).map((turn) => Number(turn.toFixed(6))) as Turns);
  const grounded = isGrounded ?? instance.grounded;
  const isJointed = isPositionedByJoint(instance.id, assembly, state);
  const isComplete = [...position, ...turns].every((value) => value !== undefined);

  const submit = () =>
    run(async () => {
      if (!isComplete) return;
      const { task } = workspace.get();
      // Turns are rounded, so without an entry the exact rotation stays.
      const rotation = Object.keys(turned).length > 0 ? toQuaternion(turns as Turns) : placement.rotation;
      const next: Transform = { translation: position as Turns, rotation };
      await apply([{ type: "place_instance", assembly: assembly.id, instance: instance.id, placement: next, grounded }]);
      finishTask(task);
    });

  return (
    <Section title={`Place ${instanceName(project, assembly, instance.id)}`}>
      <form
        className="pn-form"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        {isJointed && <p className="pn-remark">A joint positions this part. Change the joint to move it.</p>}
        {AXES.map((axis, index) => (
          <LengthInput
            key={axis}
            label={`Position ${axis}`}
            units={project.units}
            value={position[index]}
            onChange={(value) => setMoved({ ...moved, [index]: value })}
          />
        ))}
        {AXES.map((axis, index) => (
          <AngleInput
            key={axis}
            label={`Turn about ${axis}`}
            value={turns[index]}
            onChange={(value) => setTurned({ ...turned, [index]: value })}
          />
        ))}
        <Checkbox label="Fixed in place" value={grounded} onChange={setGrounded} />
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="pn-buttons">
          <Button type="submit" variant="primary" disabled={busy || !isComplete}>
            Apply
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}
