import type { Feature, FeatureStatus, Part, PartState } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { sentence } from "../../../shared/ipc/failure";
import { selectFeature, useSelection } from "../../../shared/state/selection";
import { startTask } from "../../../shared/state/workspace";
import { ErrorNote, Section } from "../../../shared/ui";
import { Row } from "./Row";
import { StepProblem } from "./StepProblem";
import { useEdits } from "./useEdits";

interface FeatureTreeProps {
  part: Part;
  state: PartState | undefined;
}

function open({ id, kind }: Feature): void {
  selectFeature(id);
  startTask({ type: kind.type === "sketch" ? "sketch" : "edit_feature", feature: id });
}

/** The part's steps in build order, with what went wrong beside each. */
export function FeatureTree({ part, state }: FeatureTreeProps) {
  const selected = useSelection((selection) => selection.feature);
  const { failure, edit } = useEdits();
  const broken = part.features.filter(({ id }) => state?.features[id]?.type === "failed").length;
  return (
    <Section title={broken > 0 ? `Steps, ${broken} failed` : "Steps"}>
      {part.features.length === 0 && <p className="ui-empty">Start with a sketch, then turn it into a solid.</p>}
      <ul className="pn-list" aria-label={`Steps of ${part.name}`}>
        {part.features.map((feature) => {
          const { id, name, kind } = feature;
          const status = state?.features[id];
          const remark = status?.type === "ok" && status.remark;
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
            />
          );
        })}
      </ul>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Section>
  );
}

function statusIcon(status: FeatureStatus | undefined): IconName | undefined {
  if (status?.type === "failed") return "error";
  return status?.type === "skipped" ? "skipped" : undefined;
}

function isBroken(status: FeatureStatus | undefined): status is Exclude<FeatureStatus, { type: "ok" }> {
  return status !== undefined && status.type !== "ok";
}
