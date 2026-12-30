import { useMemo } from "react";

import type { Feature, FeatureId, FeatureKind, Part, PartState } from "../../shared/contract";
import type { Camera } from "../../shared/geometry/camera";
import { frameOf } from "../../shared/geometry/planes";
import { useSelection } from "../../shared/state/selection";
import { buildFigure } from "./model/figure";
import { sketchView } from "./model/view";
import { EntityShapes } from "./overlay/EntityShapes";

interface IdleSketchesProps {
  part: Part;
  state: PartState | undefined;
  camera: Camera;
}

const NOTHING: ReadonlySet<string> = new Set();

/** The sketches no step uses yet, and the selected one, so that a sketch stays visible after drawing it. */
export function IdleSketches({ part, state, camera }: IdleSketchesProps) {
  const selected = useSelection((selection) => selection.feature);
  const shown = useMemo(() => {
    const used = new Set(part.features.flatMap(({ kind }) => sketchesOf(kind)));
    return part.features.filter(({ id }) => id === selected || !used.has(id));
  }, [part, selected]);
  return (
    <svg className="sk-canvas sk-idle" width={camera.width} height={camera.height} aria-hidden="true">
      {shown.map((step) => (
        <IdleSketch key={step.id} step={step} state={state} camera={camera} />
      ))}
    </svg>
  );
}

function IdleSketch({ step: { id, kind }, state, camera }: Omit<IdleSketchesProps, "part"> & { step: Feature }) {
  const sketch = kind.type === "sketch" ? kind.sketch : undefined;
  const figure = useMemo(() => sketch && buildFigure(sketch, state, id), [sketch, state, id]);
  const plane = state?.sketch_planes[id];
  const view = useMemo(() => plane && sketchView(camera, frameOf(plane)), [camera, plane]);
  if (!figure || !view) return null;
  return (
    <g data-sketch={id}>
      <EntityShapes figure={figure} view={view} selected={[]} conflicting={NOTHING} going={NOTHING} hovered={undefined} />
    </g>
  );
}

function sketchesOf(kind: FeatureKind): FeatureId[] {
  switch (kind.type) {
    case "extrude":
    case "revolve":
    case "hole":
      return [kind.sketch];
    case "sweep":
      return [kind.profile, kind.path];
    case "loft":
      return kind.profiles;
    default:
      return [];
  }
}
