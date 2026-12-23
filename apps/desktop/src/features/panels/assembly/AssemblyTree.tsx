import type { Assembly, AssemblyState, Project } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { instanceName } from "../../../shared/model/lookup";
import { startTask, useTask } from "../../../shared/state/workspace";
import { ErrorNote, IconButton, Section } from "../../../shared/ui";
import { Row } from "../project/Row";
import { useEdits } from "../project/useEdits";
import { AT_ORIGIN } from "./InstanceForms";

interface AssemblyTreeProps {
  project: Project;
  assembly: Assembly;
  state: AssemblyState | undefined;
}

const MOTION_NAMES = {
  rigid: "Rigid",
  revolute: "Revolute",
  slider: "Slider",
  cylindrical: "Cylindrical",
  planar: "Planar",
};

export function AssemblyTree({ project, assembly, state }: AssemblyTreeProps) {
  const task = useTask();
  const { failure, edit } = useEdits();
  const nameOf = (id: string) => instanceName(project, assembly, id);
  return (
    <>
      <Section
        title="Parts in this assembly"
        actions={<IconButton icon="insert" label="Insert part" onClick={() => startTask({ type: "insert_part" })} />}
      >
        {assembly.instances.length === 0 && <p className="ui-empty">Insert a part to start.</p>}
        <ul className="pn-list" aria-label="Parts in this assembly">
          {assembly.instances.map(({ id, grounded, placement }) => {
            const isMissing = state?.missing_parts.includes(id);
            const open = () => startTask({ type: "place_instance", instance: id });
            return (
              <Row
                key={id}
                icon={isMissing ? "error" : grounded ? "ground" : "part"}
                name={nameOf(id)}
                tone={isMissing ? "failed" : undefined}
                note={isMissing ? "Its part was deleted." : grounded ? "Fixed in place" : undefined}
                isCurrent={task.type === "place_instance" && task.instance === id}
                onSelect={open}
                onOpen={open}
                onDelete={() => edit({ type: "delete_instance", assembly: assembly.id, instance: id })}
                actions={[
                  {
                    icon: "ground",
                    label: grounded ? "Release" : "Fix in place",
                    run: () =>
                      edit({
                        type: "place_instance",
                        assembly: assembly.id,
                        instance: id,
                        placement: state?.placements[id] ?? placement ?? AT_ORIGIN,
                        grounded: !grounded,
                      }),
                  },
                ]}
              />
            );
          })}
        </ul>
      </Section>
      <Section
        title="Joints"
        actions={
          <IconButton
            icon="insert"
            label="Add joint"
            disabled={assembly.instances.length < 2}
            onClick={() => startTask({ type: "add_joint" })}
          />
        }
      >
        {assembly.joints.length === 0 && <p className="ui-empty">A joint lines up two parts.</p>}
        <ul className="pn-list" aria-label="Joints">
          {assembly.joints.map((joint) => {
            const { id, name, motion, parent, child } = joint;
            const broken = state?.broken_joints[id];
            const open = () => startTask({ type: "edit_joint", joint: id });
            return (
              <Row
                key={id}
                icon={broken ? "error" : "joint"}
                name={name || MOTION_NAMES[motion.type]}
                tone={broken ? "failed" : undefined}
                note={
                  broken
                    ? sentence(broken)
                    : `${MOTION_NAMES[motion.type]}, ${nameOf(parent.instance)} to ${nameOf(child.instance)}`
                }
                isCurrent={task.type === "edit_joint" && task.joint === id}
                onSelect={open}
                onOpen={open}
                onRename={(next) => edit({ type: "edit_joint", assembly: assembly.id, joint: { ...joint, name: next } })}
                onDelete={() => edit({ type: "delete_joint", assembly: assembly.id, joint: id })}
              />
            );
          })}
        </ul>
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
      </Section>
    </>
  );
}
