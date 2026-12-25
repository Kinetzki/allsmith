import { useState } from "react";

import type { BoardOutline, FeatureId, PartId, Project } from "../../../shared/contract";
import { featureName } from "../../../shared/model/lookup";
import { openDocument, startTask } from "../../../shared/state/workspace";
import { Button, Select } from "../../../shared/ui";
import { isSketch } from "../model/sketchEdge";

type SketchOutline = Extract<BoardOutline, { type: "sketch" }>;

export const followed = ({ parts }: Project, { part, sketch }: SketchOutline): string => {
  const found = parts.find(({ id }) => id === part);
  return found ? `Follows ${found.name}, ${featureName(found.features, sketch)}` : "Follows a deleted part";
};

interface SketchEdgeProps {
  project: Project;
  outline: BoardOutline;
  /** Resolves to why the board cannot follow this sketch. */
  onFollow(outline: SketchOutline): Promise<string | undefined>;
}

/** The board can end where a sketch of a part does, such as the inside of its case. */
export function SketchEdge({ project, outline, onFollow }: SketchEdgeProps) {
  const [chosen, setChosen] = useState<{ part: PartId; sketch: FeatureId | undefined }>();
  const [refusal, setRefusal] = useState<string>();
  const parts = project.parts.filter(({ features }) => features.some(isSketch));
  const now = outline.type === "sketch" ? outline : undefined;
  const part = parts.find(({ id }) => id === (chosen ?? now)?.part) ?? parts[0];
  const sketches = part?.features.filter(isSketch) ?? [];
  const sketch = (sketches.find(({ id }) => id === (chosen ?? now)?.sketch) ?? sketches[0])?.id;
  const choose = (next: { part: PartId; sketch: FeatureId | undefined }) => {
    setChosen(next);
    setRefusal(undefined);
  };
  const follow = async (next: SketchOutline) => setRefusal(await onFollow(next));

  return (
    <fieldset>
      <legend>Sketch of a part</legend>
      {part && sketch ? (
        <>
          <p>The edge follows the sketch. Its coordinates are those of the board.</p>
          <Select
            label="Part"
            value={part.id}
            options={parts.map(({ id, name }) => ({ value: id, label: name }))}
            onChange={(id) => choose({ part: id, sketch: undefined })}
          />
          <Select
            label="Sketch"
            value={sketch}
            options={sketches.map(({ id, name }) => ({ value: id, label: name }))}
            onChange={(id) => choose({ part: part.id, sketch: id })}
            error={refusal}
          />
          <Button
            icon="sketch"
            disabled={now?.part === part.id && now.sketch === sketch}
            onClick={() => void follow({ type: "sketch", part: part.id, sketch })}
          >
            Follow the sketch
          </Button>
        </>
      ) : (
        <p>No part has a sketch yet.</p>
      )}
    </fieldset>
  );
}

interface FollowedSketchProps {
  project: Project;
  outline: SketchOutline;
  /** Missing when the sketch gives no edge that could be kept. */
  onKeep: (() => void) | undefined;
}

/** What can be done about the edge while the board follows a sketch. */
export function FollowedSketch({ project, outline: { part, sketch }, onKeep }: FollowedSketchProps) {
  const isThere = project.parts.some(({ id, features }) => id === part && features.some((step) => step.id === sketch));
  const openSketch = () => {
    openDocument({ type: "part", id: part });
    startTask({ type: "sketch", feature: sketch });
  };
  return (
    <div className="bd-choices">
      {isThere && (
        <Button icon="sketch" onClick={openSketch}>
          Open the sketch
        </Button>
      )}
      {onKeep && <Button onClick={onKeep}>Stop following and keep the edge</Button>}
    </div>
  );
}
