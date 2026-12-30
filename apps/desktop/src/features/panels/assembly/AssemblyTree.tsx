import type { ReactNode } from "react";

import type { Assembly, AssemblyState, Instance, Project } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { sentence } from "../../../shared/ipc/failure";
import { whyNoBody } from "../../../shared/model/boxes";
import { jointsToRepeat } from "../../../shared/model/joints";
import { instanceName } from "../../../shared/model/lookup";
import { AT_ORIGIN, hasBody, memberId } from "../../../shared/model/members";
import { bodiesOfInstance, useHiding } from "../../../shared/state/hiding";
import { openDocument, startTask, useTask } from "../../../shared/state/workspace";
import { Button, ErrorNote, IconButton, type MenuEntry, Section } from "../../../shared/ui";
import { Eye } from "../project/Eye";
import { Row } from "../project/Row";
import { useEdits } from "../project/useEdits";
import { insertions } from "./insertions";
import { jointName, MOTION_NAMES } from "./motions";

interface AssemblyTreeProps {
  project: Project;
  assembly: Assembly;
  state: AssemblyState | undefined;
}

const MEMBERS = "Parts and boards in this assembly";

function iconOf(instance: Instance): IconName {
  if ("board" in instance) return "board";
  return instance.grounded ? "ground" : "part";
}

/** `obstacle` is why the board has no body. */
function noteOf(instance: Instance, isMissing: boolean, obstacle: string | undefined): ReactNode {
  if (isMissing) return "board" in instance ? "Its board was deleted." : "Its part was deleted.";
  if (obstacle !== undefined && "board" in instance) {
    return (
      <>
        <p>{whyNoBody(obstacle)}</p>
        <Button onClick={() => openDocument({ type: "board", id: instance.board })}>Open the board</Button>
      </>
    );
  }
  return instance.grounded ? "Fixed in place" : undefined;
}

/** What is done with an instance less often. */
function entriesFor({ parts }: Project, assembly: Assembly, instance: Instance): MenuEntry[] {
  const { id } = instance;
  const hasOtherParts = parts.some((part) => part.id !== memberId(instance));
  const exchange: MenuEntry = {
    type: "item",
    label: "Exchange for another part…",
    lack: hasOtherParts ? undefined : "needs another part",
    run: () => startTask({ type: "exchange_part", instance: id }),
  };
  const repeat: MenuEntry = {
    type: "item",
    label: "Repeat at other places…",
    lack: jointsToRepeat(assembly, id).length > 0 ? undefined : "needs a joint",
    run: () => startTask({ type: "repeat_instance", instance: id }),
  };
  return "board" in instance ? [repeat] : [exchange, repeat];
}

export function AssemblyTree({ project, assembly, state }: AssemblyTreeProps) {
  const task = useTask();
  const { failure, edit } = useEdits();
  const hiding = useHiding(assembly.id);
  const nameOf = (id: string) => instanceName(project, assembly, id);
  return (
    <>
      <Section
        title={MEMBERS}
        actions={
          <div className="pn-insertions">
            {insertions(project).map(({ label, missing, task: begun, ...button }) => (
              <IconButton
                key={label}
                {...button}
                label={label}
                title={missing ? `${label}: ${missing}` : label}
                disabled={missing !== false}
                onClick={() => startTask(begun)}
              />
            ))}
          </div>
        }
      >
        {assembly.instances.length === 0 && <p className="ui-empty">Insert a part or a board to start.</p>}
        <ul className="pn-list" aria-label={MEMBERS}>
          {assembly.instances.map((instance) => {
            const { id, grounded, placement } = instance;
            const isMissing = state?.missing_parts.includes(id) ?? false;
            const open = () => startTask({ type: "place_instance", instance: id });
            return (
              <Row
                key={id}
                icon={isMissing ? "error" : iconOf(instance)}
                name={nameOf(id)}
                tone={isMissing ? "failed" : undefined}
                note={noteOf(instance, isMissing, state?.without_body[id])}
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
                more={entriesFor(project, assembly, instance)}
                mark={hasBody(id, state) && <Eye name={nameOf(id)} bodies={bodiesOfInstance(id)} hiding={hiding} />}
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
            const { id, motion, parent, child } = joint;
            const broken = state?.broken_joints[id];
            const open = () => startTask({ type: "edit_joint", joint: id });
            return (
              <Row
                key={id}
                icon={broken ? "error" : "joint"}
                name={jointName(joint)}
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
