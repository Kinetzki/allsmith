import { DrawingPane, DrawingPanel, DrawingToolbar } from "../../features/drawing";
import type { Drawing, Project } from "../../shared/contract";
import { informExported } from "../exchange";
import { Layout } from "./Layout";

export function DrawingWorkspace({ project, drawing }: { project: Project; drawing: Drawing }) {
  return (
    <Layout
      toolbar={<DrawingToolbar project={project} drawing={drawing} onExported={informExported} />}
      main={<DrawingPane drawing={drawing} />}
      panel={<DrawingPanel project={project} drawing={drawing} />}
    />
  );
}
