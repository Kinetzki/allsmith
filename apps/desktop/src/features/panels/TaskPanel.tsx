import type { Assembly, AssemblyState, Part, PartState, Project } from "../../shared/contract";
import { useTask } from "../../shared/state/workspace";
import { BillOfMaterialsPanel, InterferencePanel } from "./assembly/Checks";
import { InsertPartForm, PlacementForm } from "./assembly/InstanceForms";
import { JointForm } from "./assembly/JointForm";
import { hasForm } from "./forms/definitions";
import { FeatureEditor, FeatureForm } from "./forms/FeatureForm";
import { SelectionInfo } from "./project/SelectionInfo";

/** What the user is doing in a part, or facts about the selection when idle. */
export function PartTaskPanel({ part, state }: { part: Part; state: PartState | undefined }) {
  const task = useTask();
  if (task.type === "add_feature" && hasForm(task.kind)) {
    return <FeatureForm key={task.kind} part={part} state={state} type={task.kind} />;
  }
  const edited = task.type === "edit_feature" && part.features.find(({ id }) => id === task.feature);
  if (edited) return <FeatureEditor part={part} state={state} feature={edited} />;
  return <SelectionInfo part={part} />;
}

interface AssemblyTaskPanelProps {
  project: Project;
  assembly: Assembly;
  state: AssemblyState | undefined;
}

export function AssemblyTaskPanel({ project, assembly, state }: AssemblyTaskPanelProps) {
  const task = useTask();
  const common = { project, assembly };
  switch (task.type) {
    case "insert_part":
      return <InsertPartForm {...common} />;
    case "place_instance": {
      const instance = assembly.instances.find(({ id }) => id === task.instance);
      return instance ? <PlacementForm key={instance.id} {...common} state={state} instance={instance} /> : null;
    }
    case "add_joint":
      return <JointForm key="new" {...common} />;
    case "edit_joint": {
      const joint = assembly.joints.find(({ id }) => id === task.joint);
      return joint ? <JointForm key={joint.id} {...common} joint={joint} /> : null;
    }
    case "interference":
      return <InterferencePanel {...common} />;
    case "bill_of_materials":
      return <BillOfMaterialsPanel assembly={assembly} />;
    default:
      return <SelectionInfo part={undefined} />;
  }
}
