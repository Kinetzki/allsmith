import { FeatureToolbar, FeatureTree, PartTaskPanel } from "../../features/panels";
import {
  IdleSketches,
  NewSketchPanel,
  SketchOverlay,
  SketchPanel,
  SketchToolbar,
  useSketchFocus,
  useSketchPlane,
} from "../../features/sketch";
import { ViewportPane } from "../../features/viewport";
import type { Part, PartState, Snapshot } from "../../shared/contract";
import { useTask } from "../../shared/state/workspace";
import { exportSketch } from "../exchange";
import type { Contents } from "./Layout";

interface PartProps {
  part: Part;
  state: PartState | undefined;
}

export function partContents(snapshot: Snapshot, part: Part): Contents {
  const shown = { part, state: snapshot.parts[part.id] };
  return {
    toolbar: <PartToolbar {...shown} />,
    tree: <FeatureTree {...shown} onExport={(sketch) => void exportSketch(part.id, sketch)} />,
    main: <PartPane {...shown} />,
    panel: <PartPanel {...shown} />,
  };
}

function useOpenSketch({ id }: Part) {
  const task = useTask();
  return task.type === "sketch" ? { part: id, feature: task.feature } : undefined;
}

function PartToolbar({ part, state }: PartProps) {
  const sketch = useOpenSketch(part);
  return sketch ? <SketchToolbar target={sketch} /> : <FeatureToolbar part={part} state={state} />;
}

function PartPane({ part, state }: PartProps) {
  const sketch = useOpenSketch(part);
  const plane = useSketchPlane(sketch);
  const focus = useSketchFocus(sketch, plane);
  return (
    <ViewportPane
      document={{ type: "part", id: part.id }}
      focus={focus}
      emptyHint={part.features.length > 0 ? "Turn the sketch into a solid with one of the tools above." : "Draw a sketch to start."}
      scenery={sketch ? undefined : (camera) => <IdleSketches part={part} state={state} camera={camera} />}
      overlay={sketch && plane ? (camera) => <SketchOverlay target={sketch} plane={plane} camera={camera} /> : undefined}
    />
  );
}

function PartPanel({ part, state }: PartProps) {
  const task = useTask();
  const sketch = useOpenSketch(part);
  const plane = useSketchPlane(sketch);
  if (sketch) return <SketchPanel target={sketch} plane={plane} />;
  if (task.type === "new_sketch") return <NewSketchPanel part={part.id} />;
  return <PartTaskPanel part={part} state={state} />;
}
