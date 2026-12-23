import type { ReactNode } from "react";

import { DrawingPane, DrawingPanel, DrawingToolbar } from "../features/drawing";
import {
  AssemblyTaskPanel,
  AssemblyToolbar,
  AssemblyTree,
  FeatureToolbar,
  FeatureTree,
  PartTaskPanel,
  ProjectBrowser,
} from "../features/panels";
import {
  IdleSketches,
  NewSketchPanel,
  SketchOverlay,
  SketchPanel,
  SketchToolbar,
  useSketchFocus,
  useSketchPlane,
} from "../features/sketch";
import { ViewportPane } from "../features/viewport";
import type { Assembly, Drawing, Part, Snapshot } from "../shared/contract";
import { assemblyOf, drawingOf, partOf } from "../shared/model/lookup";
import { useDocument, useTask } from "../shared/state/workspace";
import { AgentBanner } from "./AgentBanner";
import { ErrorBoundary } from "./ErrorBoundary";
import { informExported } from "./exchange";

/** Tools on top, the project on the left, the open document in the middle, its details on the right. */
export function Workspace({ snapshot }: { snapshot: Snapshot }) {
  const document = useDocument();
  const { project } = snapshot;
  const part = partOf(project, document);
  if (part) return <PartWorkspace key={part.id} snapshot={snapshot} part={part} />;
  const assembly = assemblyOf(project, document);
  if (assembly) return <AssemblyWorkspace key={assembly.id} snapshot={snapshot} assembly={assembly} />;
  const drawing = drawingOf(project, document);
  if (drawing) return <DrawingWorkspace key={drawing.id} snapshot={snapshot} drawing={drawing} />;
  return (
    <Layout
      main={<p className="ap-nothing">Add a part with the plus sign on the left to start modelling.</p>}
      toolbar={null}
      tree={null}
      panel={null}
    />
  );
}

function PartWorkspace({ snapshot, part }: { snapshot: Snapshot; part: Part }) {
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

function AssemblyWorkspace({ snapshot, assembly }: { snapshot: Snapshot; assembly: Assembly }) {
  const { project } = snapshot;
  const state = snapshot.assemblies[assembly.id];
  return (
    <Layout
      toolbar={<AssemblyToolbar project={project} assembly={assembly} />}
      tree={<AssemblyTree project={project} assembly={assembly} state={state} />}
      main={<ViewportPane document={{ type: "assembly", id: assembly.id }} emptyHint="Insert a part to start." />}
      panel={<AssemblyTaskPanel project={project} assembly={assembly} state={state} />}
    />
  );
}

function DrawingWorkspace({ snapshot: { project }, drawing }: { snapshot: Snapshot; drawing: Drawing }) {
  return (
    <Layout
      toolbar={<DrawingToolbar project={project} drawing={drawing} onExported={informExported} />}
      tree={null}
      main={<DrawingPane drawing={drawing} />}
      panel={<DrawingPanel project={project} drawing={drawing} />}
    />
  );
}

interface LayoutProps {
  toolbar: ReactNode;
  tree: ReactNode;
  main: ReactNode;
  panel: ReactNode;
}

function Layout({ toolbar, tree, main, panel }: LayoutProps) {
  return (
    <div className="ap-workspace">
      <div className="ap-toolbar">{toolbar}</div>
      <aside className="ap-side ap-left" aria-label="Project and steps">
        <ErrorBoundary area="The project panel">
          <ProjectBrowser />
          {tree}
        </ErrorBoundary>
      </aside>
      <main className="ap-main">
        <AgentBanner />
        <div className="ap-document">
          <ErrorBoundary area="The view">{main}</ErrorBoundary>
        </div>
      </main>
      <aside className="ap-side ap-right" aria-label="Details">
        <ErrorBoundary area="The details panel">{panel}</ErrorBoundary>
      </aside>
    </div>
  );
}
