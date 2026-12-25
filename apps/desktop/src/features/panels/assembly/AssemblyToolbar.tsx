import type { Assembly, Project } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { startTask, type Task, useTask } from "../../../shared/state/workspace";
import { ToolButton } from "../../../shared/ui";

export function AssemblyToolbar({ project, assembly }: { project: Project; assembly: Assembly }) {
  const active = useTask().type;
  const count = assembly.instances.length;
  const hasNothing = project.parts.length + project.boards.length === 0;
  const tools: { icon: IconName; label: string; task: Task; missing: string | false }[] = [
    { icon: "insert", label: "Insert part", task: { type: "insert_part" }, missing: hasNothing && "The project has no parts" },
    { icon: "joint", label: "Joint", task: { type: "add_joint" }, missing: count < 2 && "Needs two parts" },
    { icon: "interference", label: "Interference", task: { type: "interference" }, missing: count < 2 && "Needs two parts" },
    { icon: "list", label: "Materials", task: { type: "bill_of_materials" }, missing: false },
  ];
  return (
    <div className="ui-toolbar" role="toolbar" aria-label="Assembly">
      {tools.map(({ icon, label, task, missing }) => (
        <ToolButton
          key={label}
          icon={icon}
          label={label}
          title={missing ? `${label}: ${missing}` : label}
          active={active === task.type}
          disabled={missing !== false}
          onClick={() => startTask(task)}
        />
      ))}
    </div>
  );
}
