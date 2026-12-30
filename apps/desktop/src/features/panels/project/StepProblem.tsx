import type { Command, Feature, FeatureStatus, PartId } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { featureName } from "../../../shared/model/lookup";
import { apply } from "../../../shared/state/session";
import { Button, ErrorNote, useAction } from "../../../shared/ui";

interface StepProblemProps {
  part: PartId;
  feature: Feature;
  status: FeatureStatus;
  features: Feature[];
}

/** Why a step has no result. */
export function StepProblem({ part, feature, status, features }: StepProblemProps) {
  if (status.type === "ok") return null;
  if (status.type === "skipped") return <p>Not built, because {featureName(features, status.blocked_by)} failed.</p>;
  if (status.type === "off") {
    const isItself = status.because_of === feature.id;
    return <p>{isItself ? "Switched off." : `Off, because ${featureName(features, status.because_of)} is switched off.`}</p>;
  }
  return (
    <>
      <p>{sentence(status.message)}</p>
      {(status.code === "KERNEL_CRASH" || status.code === "KERNEL_TIMEOUT") && <Retry part={part} feature={feature} />}
    </>
  );
}

function Retry({ part, feature }: { part: PartId; feature: Feature }) {
  const { busy, failure, run } = useAction();
  return (
    <>
      <Button disabled={busy} onClick={() => void run(() => apply([sameAgain(part, feature)], `Try ${feature.name} again`))}>
        Try again
      </Button>
      {failure && <ErrorNote>It failed again: {failure.message}</ErrorNote>}
    </>
  );
}

/** The session builds a step that crashed or hung again only when the step itself is edited. */
function sameAgain(part: PartId, { id, kind }: Feature): Command {
  return kind.type === "sketch"
    ? { type: "edit_sketch", part, sketch: id, edits: [{ type: "set_plane", plane: kind.sketch.plane }] }
    : { type: "edit_feature", part, feature: id, kind };
}
