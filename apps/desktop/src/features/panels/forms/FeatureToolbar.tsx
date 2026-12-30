import type { Part, PartState } from "../../../shared/contract";
import { FEATURE_LABELS } from "../../../shared/model/features";
import { startTask, useTask } from "../../../shared/state/workspace";
import { ToolButton } from "../../../shared/ui";
import { type FormType, REPEATABLE } from "./definitions";

const GROUPS: FormType[][] = [
  ["extrude", "revolve", "sweep", "loft"],
  ["hole", "thread", "fillet", "chamfer", "shell", "text"],
  ["linear_pattern", "circular_pattern", "mirror"],
  ["move_bodies", "split_body", "boolean"],
];

const SHORT_LABELS: Partial<Record<FormType, string>> = {
  linear_pattern: "Linear",
  circular_pattern: "Circular",
  move_bodies: "Move",
  split_body: "Split",
  boolean: "Combine",
};

/** What a new step needs before it can be started. */
function missingFor(type: FormType, part: Part, state: PartState | undefined): string | undefined {
  const hasSketch = part.features.some(({ kind }) => kind.type === "sketch");
  const bodies = state?.bodies.length ?? 0;
  switch (type) {
    case "extrude":
    case "revolve":
    case "sweep":
    case "loft":
      return hasSketch ? undefined : "Draw a sketch first";
    case "hole":
      return hasSketch && bodies > 0 ? undefined : "Needs a body and a sketch with points";
    case "text":
      return undefined;
    case "thread":
    case "fillet":
    case "chamfer":
    case "shell":
    case "move_bodies":
    case "split_body":
      return bodies > 0 ? undefined : "Needs a body";
    case "boolean":
      return bodies > 1 ? undefined : "Needs two bodies";
    default:
      return part.features.some(({ kind }) => REPEATABLE.includes(kind.type)) ? undefined : "Needs a step to repeat";
  }
}

export function FeatureToolbar({ part, state }: { part: Part; state: PartState | undefined }) {
  const task = useTask();
  return (
    <div className="ui-toolbar" role="toolbar" aria-label="Part features">
      <ToolButton
        icon="sketch"
        label="Sketch"
        active={task.type === "new_sketch"}
        onClick={() => startTask({ type: "new_sketch" })}
      />
      {GROUPS.map((types) => (
        <div key={types[0]} className="ui-toolbar" role="group">
          <span className="ui-toolbar-divider" />
          {types.map((type) => {
            const missing = missingFor(type, part, state);
            return (
              <ToolButton
                key={type}
                icon={type}
                label={SHORT_LABELS[type] ?? FEATURE_LABELS[type]}
                title={missing ? `${FEATURE_LABELS[type]}: ${missing}` : FEATURE_LABELS[type]}
                active={task.type === "add_feature" && task.kind === type}
                disabled={missing !== undefined}
                onClick={() => startTask({ type: "add_feature", kind: type })}
              />
            );
          })}
        </div>
      ))}
    </div>
  );
}
