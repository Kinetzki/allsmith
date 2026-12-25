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
import type { Part, Snapshot } from "../../shared/contract";
import { useTask } from "../../shared/state/workspace";
import { Layout } from "./Layout";

export function PartWorkspace({ snapshot, part }: { snapshot: Snapshot; part: Part }) {
  const task = useTask();
  const state = snapshot.parts[part.id];
  const sketch = task.type === "sketch" ? { part: part.id, feature: task.feature } : undefined;
  const plane = useSketchPlane(sketch);
  const focus = useSketchFocus(sketch, plane);
  return (
    <Layout
      toolbar={sketch ? <SketchToolbar target={sketch} /> : <FeatureToolbar part={part} state={state} />}
      tree={<FeatureTree part={part} state={state} />}
      main={
        <ViewportPane
          document={{ type: "part", id: part.id }}
          focus={focus}
          emptyHint={part.features.length > 0 ? "Turn the sketch into a solid with one of the tools above." : "Draw a sketch to start."}
          scenery={sketch ? undefined : (camera) => <IdleSketches part={part} state={state} camera={camera} />}
          overlay={
            sketch && plane ? (camera) => <SketchOverlay target={sketch} plane={plane} camera={camera} /> : undefined
          }
        />
      }
      panel={
        sketch ? (
          <SketchPanel target={sketch} plane={plane} />
        ) : task.type === "new_sketch" ? (
          <NewSketchPanel part={part.id} />
        ) : (
          <PartTaskPanel part={part} state={state} />
        )
      }
    />
  );
}
