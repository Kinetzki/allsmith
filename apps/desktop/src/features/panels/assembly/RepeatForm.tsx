import { useState } from "react";

import type {
  Assembly,
  DimensionTarget,
  Instance,
  Joint,
  JointId,
  Project,
  Repeated,
  ShapeKind,
} from "../../../shared/contract";
import { ShapesField } from "../../../shared/fields/ShapesField";
import { jointsToRepeat } from "../../../shared/model/joints";
import { instanceName } from "../../../shared/model/lookup";
import { instanceIn, memberName } from "../../../shared/model/members";
import { repeatInstance } from "../../../shared/state/session";
import { endTask, finishTask, workspace } from "../../../shared/state/workspace";
import { Button, Checkbox, ErrorNote, Section, Select, useAction } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { refuseShapeless } from "./holding";
import { jointName } from "./motions";
import { andTheOthers, others } from "./others";

type Where = "equal" | "picked";

const WHERE: { value: Where; label: string }[] = [
  { value: "equal", label: "All equal places" },
  { value: "picked", label: "Places that I pick" },
];

interface RepeatFormProps {
  project: Project;
  assembly: Assembly;
  instance: Instance;
}

/** Adds more of the same wherever it could sit in the same way, such as a screw in the other holes of a plate. */
export function RepeatForm({ project, assembly, instance }: RepeatFormProps) {
  const joints = jointsToRepeat(assembly, instance.id);
  const [chosen, choose] = useState<JointId>();
  const [where, setWhere] = useState<Where>("equal");
  const [picked, setPicked] = useState<DimensionTarget[]>([]);
  const [showGaps, setShowGaps] = useState(false);
  const [isOnAll, setOnAll] = useState(false);
  const [answer, setAnswer] = useState<Repeated>();
  const { busy, failure, run } = useAction();
  const nameOf = (id: string) => instanceName(project, assembly, id);
  const title = `Repeat ${nameOf(instance.id)}`;
  if (answer) return <AlreadyThere title={title} {...answer} nameOf={nameOf} />;

  const holding = ({ parent, child }: Joint) => (child.instance === instance.id ? parent : child);
  const joint = joints.find(({ id }) => id === chosen) ?? joints[0];
  const holder = joint && instanceIn(assembly, holding(joint).instance);
  const alike = holder ? others(assembly, holder) : [];
  if (!joint || !holder) return null;

  const { at } = holding(joint);
  // What sits on the rim of a hole would be placed halfway down when the wall of another one is picked.
  const accepts: ShapeKind[] = at.type === "shape" ? [at.shape.kind] : ["face", "edge"];
  const noun = accepts.join(" or ");
  // Another joint can lead to another holder.
  const places = picked.filter((place) => place.instance === holder.id);
  const isPicking = where === "picked";

  const repeat = async () => {
    if (isPicking && places.length === 0) return setShowGaps(true);
    await run(async () => {
      const { task } = workspace.get();
      const next = await repeatInstance(assembly.id, {
        instance: instance.id,
        joint: joint.id,
        ...(isPicking && { places: places.map(({ shape }) => shape) }),
        on_every_copy: isOnAll && alike.length > 0,
      });
      if (next.taken.length === 0) finishTask(task);
      else setAnswer(next);
    });
  };
  return (
    <Section title={title}>
      <form
        className="pn-form"
        onSubmit={(event) => {
          event.preventDefault();
          void repeat();
        }}
      >
        {joints.length > 1 && (
          <Select
            label="Joint"
            value={joint.id}
            options={joints.map((one) => ({ value: one.id, label: `${jointName(one)}, to ${nameOf(holding(one).instance)}` }))}
            onChange={choose}
          />
        )}
        <Select<Where> label="Where" value={where} options={WHERE} onChange={setWhere} />
        {isPicking ? (
          <ShapesField
            label=""
            accepts={accepts}
            autoPick
            refuse={(shape) => (shape.instance === holder.id ? refuseShapeless(shape) : `Pick places on ${nameOf(holder.id)}.`)}
            prompt={`Pick the ${noun}s in the 3D view`}
            value={places}
            onChange={setPicked}
            error={showGaps && places.length === 0 ? `Pick at least one ${noun}.` : undefined}
          />
        ) : (
          <p className="pn-remark">
            Puts one more at every hole and round edge of {nameOf(holder.id)} that has the same size, direction and height as
            the one it is joined to.
          </p>
        )}
        {alike.length > 0 && (
          <Checkbox
            label={`Also on ${andTheOthers(alike.length, memberName(project, holder))}`}
            value={isOnAll}
            onChange={setOnAll}
          />
        )}
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="pn-buttons">
          <Button type="submit" variant="primary" disabled={busy}>
            Repeat
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}

function AlreadyThere({ title, made, taken, nameOf }: Repeated & { title: string; nameOf(id: string): string }) {
  return (
    <Section title={title}>
      <p className="ui-empty">
        {`${made.length} added. ${namesInWords(taken.map(nameOf))} ${taken.length === 1 ? "was" : "were"} there already.`}
      </p>
      <div className="pn-form">
        <div className="pn-buttons">
          <Button onClick={endTask}>Done</Button>
        </div>
      </div>
    </Section>
  );
}
