import { useState } from "react";

import type { Assembly, DimensionTarget, Joint, JointFrame, Project } from "../../../shared/contract";
import { ShapesField } from "../../../shared/fields/ShapesField";
import { newId } from "../../../shared/model/ids";
import { instanceName } from "../../../shared/model/lookup";
import { type PickedShape, selection } from "../../../shared/state/selection";
import { apply } from "../../../shared/state/session";
import { endTask, finishTask, workspace } from "../../../shared/state/workspace";
import { AngleInput, Button, Checkbox, ErrorNote, LengthInput, Section, Select, useAction } from "../../../shared/ui";
import { MOTION_OPTIONS, MOTION_VALUES, type MotionNumbers, type MotionType, numbersOf, toMotion } from "./motions";

const PICKED = "picked";

interface JointFormProps {
  project: Project;
  assembly: Assembly;
  /** The joint to change. Missing when a new one is added. */
  joint?: Joint | undefined;
}

interface Entries {
  parent: JointFrame | undefined;
  child: JointFrame | undefined;
  type: MotionType;
  numbers: MotionNumbers;
  flip: boolean;
}

/** Lines up a face or edge of one part with one of another, and sets how they may move. */
export function JointForm({ project, assembly, joint }: JointFormProps) {
  const [suggested] = useState<Entries>(() => ({ ...selectedFrames(assembly), type: "rigid", numbers: {}, flip: true }));
  // Only what the user entered. The rest follows the joint, which an agent or an undo can change meanwhile.
  const [touched, setTouched] = useState<Partial<Entries>>({});
  const saved = joint ? entriesOf(joint) : suggested;
  const { parent, child, type, flip }: Entries = { ...saved, ...touched };
  const numbers = { ...saved.numbers, ...touched.numbers };
  const enter = (entries: Partial<Entries>) => setTouched((previous) => ({ ...previous, ...entries }));
  const [showGaps, setShowGaps] = useState(false);
  const { busy, failure, run } = useAction();

  const motion = toMotion(type, numbers);
  const isSamePart = parent && child && parent.instance === child.instance;
  const submit = () => {
    if (!parent || !child || !motion || isSamePart) return setShowGaps(true);
    const next: Joint = { id: joint?.id ?? newId(), name: joint?.name ?? "", parent, child, flip, motion };
    const { task } = workspace.get();
    void run(async () => {
      await apply([{ type: joint ? "edit_joint" : "add_joint", assembly: assembly.id, joint: next }]);
      finishTask(task);
    });
  };

  const gap = (frame: JointFrame | undefined) => (showGaps && !frame ? "Pick a face or edge, or an origin." : undefined);
  const common = { project, assembly };
  return (
    <Section title={joint ? `Edit ${joint.name}` : "Add joint"}>
      <form
        className="pn-form"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <FrameField
          {...common}
          label="Fixed side"
          frame={parent}
          other={child}
          onChange={(frame) => enter({ parent: frame })}
          autoPick={!parent}
          error={gap(parent)}
        />
        <FrameField
          {...common}
          label="Moving side"
          frame={child}
          other={parent}
          onChange={(frame) => enter({ child: frame })}
          autoPick={parent !== undefined && !child}
          error={gap(child) ?? (showGaps && isSamePart ? differentFrom("fixed side") : undefined)}
        />
        <Select<MotionType> label="Motion" value={type} options={MOTION_OPTIONS} onChange={(next) => enter({ type: next })} />
        {MOTION_VALUES[type].map(({ key, label, isAngle }) => {
          const value = key in numbers ? numbers[key] : 0;
          const input = {
            label,
            value,
            onChange: (next: number | undefined) => enter({ numbers: { ...touched.numbers, [key]: next } }),
            error: showGaps && value === undefined ? "Enter a number." : undefined,
          };
          return isAngle ? <AngleInput key={key} {...input} /> : <LengthInput key={key} units={project.units} {...input} />;
        })}
        <Checkbox label="Faces look at each other" value={flip} onChange={(next) => enter({ flip: next })} />
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="pn-buttons">
          <Button type="submit" variant="primary" disabled={busy}>
            {joint ? "Apply" : "Add"}
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}

const differentFrom = (side: string) => `Pick a different part than the ${side}.`;

interface FrameFieldProps {
  label: "Fixed side" | "Moving side";
  project: Project;
  assembly: Assembly;
  frame: JointFrame | undefined;
  /** What the other side holds on to. */
  other: JointFrame | undefined;
  onChange(frame: JointFrame | undefined): void;
  autoPick: boolean;
  error?: string | undefined;
}

function FrameField({ label, project, assembly, frame, other, onChange, autoPick, error }: FrameFieldProps) {
  const isOrigin = frame?.at.type === "origin";
  const refuse = (shape: PickedShape) => {
    const isOnOtherSide = other !== undefined && other.instance === shape.instance;
    return isOnOtherSide ? differentFrom(label === "Fixed side" ? "moving side" : "fixed side") : refuseShapeless(shape);
  };
  return (
    <>
      <Select
        label={label}
        value={isOrigin ? frame.instance : PICKED}
        options={[
          { value: PICKED, label: "Face or edge" },
          ...assembly.instances.map(({ id }) => ({
            value: id,
            label: `Origin of ${instanceName(project, assembly, id)}`,
          })),
        ]}
        onChange={(next) => onChange(next === PICKED ? undefined : { instance: next, at: { type: "origin" } })}
        error={isOrigin ? error : undefined}
      />
      {!isOrigin && (
        <ShapesField
          label=""
          accepts={["face", "edge"]}
          single
          autoPick={autoPick}
          refuse={refuse}
          prompt={`Pick the ${label.toLowerCase()}`}
          value={frame?.at.type === "shape" ? [{ instance: frame.instance, shape: frame.at.shape }] : []}
          onChange={([target]) => onChange(target && toFrame(target))}
          error={error}
        />
      )}
    </>
  );
}

const toFrame = ({ instance, shape }: DimensionTarget): JointFrame | undefined =>
  instance ? { instance, at: { type: "shape", shape } } : undefined;

/** Joints need something with a clear direction. */
function refuseShapeless({ info }: PickedShape): string | undefined {
  const isUsable =
    "surface" in info ? info.surface === "plane" || info.surface === "cylinder" : info.curve !== "other";
  return isUsable ? undefined : "Pick a flat or cylindrical face, or a straight or round edge.";
}

const entriesOf = ({ parent, child, flip, motion }: Joint): Entries => ({
  parent,
  child,
  type: motion.type,
  numbers: numbersOf(motion),
  flip,
});

/** The first selected shape and the first one on another part. */
function selectedFrames({ instances }: Assembly): Pick<Entries, "parent" | "child"> {
  const usable = selection
    .get()
    .shapes.filter((shape) => instances.some(({ id }) => id === shape.instance) && !refuseShapeless(shape));
  const [first] = usable;
  const second = usable.find(({ instance }) => instance !== first?.instance);
  const frame = (shape: PickedShape | undefined) =>
    shape && toFrame({ instance: shape.instance, shape: shape.info.reference });
  return { parent: frame(first), child: frame(second) };
}
