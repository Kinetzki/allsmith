import type { Command, Feature, FeatureId, FeatureStatus, Part, PartState } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { fieldReason, sentence } from "../../../shared/ipc/failure";
import { bodiesOfStep, useHiding } from "../../../shared/state/hiding";
import { selectFeature, useSelection } from "../../../shared/state/selection";
import { startTask } from "../../../shared/state/workspace";
import { ErrorNote, type MenuEntry, Section } from "../../../shared/ui";
import { Eye } from "./Eye";
import { Row } from "./Row";
import { StepProblem } from "./StepProblem";
import { useEdits } from "./useEdits";

interface FeatureTreeProps {
  part: Part;
  state: PartState | undefined;
  /** Writes a sketch for a laser cutter. */
  onExport(sketch: FeatureId): void;
}

function open({ id, kind }: Feature): void {
  selectFeature(id);
  startTask({ type: kind.type === "sketch" ? "sketch" : "edit_feature", feature: id });
}

/** The part's steps in build order, with what went wrong beside each. */
export function FeatureTree({ part, state, onExport }: FeatureTreeProps) {
  const selected = useSelection((selection) => selection.feature);
  const { failure, edit } = useEdits();
  const hiding = useHiding(part.id);
  const broken = part.features.filter(({ id }) => state?.features[id]?.type === "failed").length;
  return (
    <Section title={broken > 0 ? `Steps, ${broken} failed` : "Steps"}>
      {part.features.length === 0 && <p className="ui-empty">Start with a sketch, then turn it into a solid.</p>}
      <ul className="pn-list" aria-label={`Steps of ${part.name}`}>
        {part.features.map((feature, index) => {
          const { id, name, kind } = feature;
          const status = state?.features[id];
          const remark = status?.type === "ok" && status.remark;
          const hasBodies = state?.bodies.some(({ feature: maker }) => maker === id);
          return (
            <Row
              key={id}
              icon={statusIcon(status) ?? kind.type}
              name={name}
              tone={isBroken(status) ? status.type : undefined}
              note={
                isBroken(status) ? (
                  <StepProblem {...{ part: part.id, feature, status }} features={part.features} />
                ) : (
                  remark && <p>{sentence(remark)}</p>
                )
              }
              isCurrent={selected === id}
              onSelect={() => selectFeature(id)}
              onOpen={() => open(feature)}
              onRename={(next) => edit({ type: "rename_feature", part: part.id, feature: id, name: next })}
              onDelete={() => edit({ type: "delete_feature", part: part.id, feature: id })}
              actions={[{ icon: "settings", label: "Edit", run: () => open(feature) }]}
              more={[...entriesFor(part, feature, index, edit), ...(kind.type === "sketch" ? exportOf(id, onExport) : [])]}
              mark={hasBodies && <Eye name={name} bodies={bodiesOfStep(id)} hiding={hiding} />}
            />
          );
        })}
      </ul>
      {failure && <ErrorNote>{fieldReason(failure)}</ErrorNote>}
    </Section>
  );
}

/** The session refuses a move past a step that this one uses, or that uses this one (A723). */
function entriesFor(
  { id: part, features }: Part,
  { id: feature, off = false }: Feature,
  index: number,
  edit: (command: Command) => void,
): MenuEntry[] {
  const [above, below, afterNext] = [features[index - 1], features[index + 1], features[index + 2]];
  const move = (before: FeatureId | null) => edit({ type: "move_feature", part, feature, before });
  return [
    {
      type: "item",
      label: off ? "Switch on" : "Switch off",
      run: () => edit({ type: "switch_feature", part, feature, off: !off }),
    },
    { type: "separator" },
    { type: "item", label: "Move up", disabled: !above, run: () => above && move(above.id) },
    { type: "item", label: "Move down", disabled: !below, run: () => move(afterNext?.id ?? null) },
  ];
}

const exportOf = (sketch: FeatureId, onExport: FeatureTreeProps["onExport"]): MenuEntry[] => [
  { type: "separator" },
  { type: "item", label: "Export cutting file…", run: () => onExport(sketch) },
];

function statusIcon(status: FeatureStatus | undefined): IconName | undefined {
  if (status?.type === "failed") return "error";
  return status?.type === "skipped" ? "skipped" : undefined;
}

function isBroken(status: FeatureStatus | undefined): status is Exclude<FeatureStatus, { type: "ok" }> {
  return status !== undefined && status.type !== "ok";
}
