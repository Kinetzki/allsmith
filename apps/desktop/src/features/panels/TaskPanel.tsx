import { BoxesPanel } from "../../shared/boxes/Boxes";
import { LostRefusal } from "../../shared/boxes/HeightField";
import type { Assembly, AssemblyState, Part, PartState, Project } from "../../shared/contract";
import { instanceIn } from "../../shared/model/members";
import { useSelection } from "../../shared/state/selection";
import { useTask } from "../../shared/state/workspace";
import { BillOfMaterialsPanel } from "./assembly/Checks";
import { ComponentInfo, type ShowOnBoard } from "./assembly/ComponentInfo";
import { ExchangeForm } from "./assembly/ExchangeForm";
import { InsertForm, PlacementForm } from "./assembly/InstanceForms";
import { InterferencePanel } from "./assembly/Interference";
import { JointForm } from "./assembly/JointForm";
import { RepeatForm } from "./assembly/RepeatForm";
import { WeightPanel } from "./assembly/WeightPanel";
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
  return <SelectionInfo model={{ type: "part", id: part.id }} part={part} />;
}

interface AssemblyTaskPanelProps {
  project: Project;
  assembly: Assembly;
  state: AssemblyState | undefined;
  /** Leads from a component to the board that it is on. */
  onShowOnBoard: ShowOnBoard;
}

/** The same for an assembly, where a component on a board can be selected as well. */
export const AssemblyTaskPanel = (props: AssemblyTaskPanelProps) => (
  <>
    <LostRefusal />
    <AssemblyTask {...props} />
  </>
);

function AssemblyTask({ project, assembly, state, onShowOnBoard }: AssemblyTaskPanelProps) {
  const task = useTask();
  const component = useSelection((selected) => selected.component);
  const common = { project, assembly };
  switch (task.type) {
    case "insert_part":
      return <InsertForm key="part" {...common} type="part" />;
    case "insert_board":
      return <InsertForm key="board" {...common} type="board" />;
    case "place_instance": {
      const instance = instanceIn(assembly, task.instance);
      return instance ? <PlacementForm key={instance.id} {...common} state={state} instance={instance} /> : null;
    }
    case "exchange_part": {
      const instance = instanceIn(assembly, task.instance);
      return instance ? <ExchangeForm key={instance.id} {...common} state={state} instance={instance} /> : null;
    }
    case "repeat_instance": {
      const instance = instanceIn(assembly, task.instance);
      return instance ? <RepeatForm key={instance.id} {...common} instance={instance} /> : null;
    }
    case "add_joint":
      return <JointForm key="new" {...common} />;
    case "edit_joint": {
      const joint = assembly.joints.find(({ id }) => id === task.joint);
      return joint ? <JointForm key={joint.id} {...common} joint={joint} /> : null;
    }
    case "interference":
      return <InterferencePanel {...common} />;
    case "boxed_components":
      return <BoxesPanel project={project} model={{ type: "assembly", id: assembly.id }} />;
    case "weight":
      return <WeightPanel {...common} />;
    case "bill_of_materials":
      return <BillOfMaterialsPanel assembly={assembly} />;
    default:
      return component ? (
        <ComponentInfo {...common} picked={component} onShowOnBoard={onShowOnBoard} />
      ) : (
        <SelectionInfo model={{ type: "assembly", id: assembly.id }} />
      );
  }
}
