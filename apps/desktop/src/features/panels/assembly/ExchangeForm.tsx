import { useState } from "react";

import type { Assembly, AssemblyState, Instance, LostJoint, PartId, Project } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { instanceName } from "../../../shared/model/lookup";
import { memberId, memberName } from "../../../shared/model/members";
import { exchangePart } from "../../../shared/state/session";
import { endTask, finishTask, startTask, workspace } from "../../../shared/state/workspace";
import { Button, Checkbox, ErrorNote, Section, Select, useAction } from "../../../shared/ui";
import { Row } from "../project/Row";
import { useEdits } from "../project/useEdits";
import { jointName } from "./motions";
import { andTheOthers, others } from "./others";

const TO_REPAIR = "Joints to repair";

interface ExchangeFormProps {
  project: Project;
  assembly: Assembly;
  state: AssemblyState | undefined;
  instance: Instance;
}

/** Puts another part in the place of this one. The joints that find nothing to hold on to are listed afterwards. */
export function ExchangeForm({ project, assembly, state, instance }: ExchangeFormProps) {
  const parts = project.parts.filter(({ id }) => id !== memberId(instance));
  const alike = others(assembly, instance);
  const [chosen, choose] = useState<PartId>();
  const [isForAll, setForAll] = useState(false);
  const [lost, setLost] = useState<LostJoint[]>([]);
  const { busy, failure, run } = useAction();
  const part = parts.find(({ id }) => id === chosen) ?? parts[0];

  // After an undo there is nothing to repair any more.
  const broken = lost.filter(({ joint }) => state?.broken_joints[joint] !== undefined);
  if (broken.length > 0) return <LostJoints assembly={assembly} lost={broken} />;

  const exchange = () =>
    run(async () => {
      if (!part) return;
      const { task } = workspace.get();
      const instances = [instance.id, ...(isForAll ? alike.map(({ id }) => id) : [])];
      const answer = await exchangePart(assembly.id, instances, part.id);
      if (answer.lost.length === 0) finishTask(task);
      else setLost(answer.lost);
    });
  return (
    <Section title={`Exchange ${instanceName(project, assembly, instance.id)}`}>
      <form
        className="pn-form"
        onSubmit={(event) => {
          event.preventDefault();
          void exchange();
        }}
      >
        <Select
          label="New part"
          value={part?.id ?? ""}
          options={parts.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={choose}
        />
        {alike.length > 0 && (
          <Checkbox
            label={`Also ${andTheOthers(alike.length, memberName(project, instance))}`}
            value={isForAll}
            onChange={setForAll}
          />
        )}
        <p className="pn-remark">A joint stays if the new part has one face or edge at the same place.</p>
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="pn-buttons">
          <Button type="submit" variant="primary" disabled={busy || !part}>
            Exchange
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}

/** Each leads to the form in which it gets another face or edge. */
function LostJoints({ assembly, lost }: { assembly: Assembly; lost: LostJoint[] }) {
  const { failure, edit } = useEdits();
  return (
    <Section title={TO_REPAIR}>
      <p className="ui-empty">These joints hold nothing now. The parts have stayed where they were.</p>
      <ul className="pn-list" aria-label={TO_REPAIR}>
        {lost.map(({ joint: id, reason }) => {
          const joint = assembly.joints.find((one) => one.id === id);
          const open = () => startTask({ type: "edit_joint", joint: id });
          return (
            joint && (
              <Row
                key={id}
                icon="error"
                name={jointName(joint)}
                tone="failed"
                note={sentence(reason)}
                isCurrent={false}
                onSelect={open}
                onOpen={open}
                onDelete={() => edit({ type: "delete_joint", assembly: assembly.id, joint: id })}
              />
            )
          );
        })}
      </ul>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="pn-form">
        <div className="pn-buttons">
          <Button onClick={endTask}>Done</Button>
        </div>
      </div>
    </Section>
  );
}
