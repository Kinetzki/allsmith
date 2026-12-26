import { DrawingPane, DrawingPanel, DrawingToolbar, ViewList } from "../../features/drawing";
import type { Drawing, Project } from "../../shared/contract";
import { informExported } from "../exchange";
import type { Contents } from "./Layout";

export const drawingContents = (project: Project, drawing: Drawing): Contents => ({
  toolbar: <DrawingToolbar project={project} drawing={drawing} onExported={informExported} />,
  tree: <ViewList drawing={drawing} />,
  main: <DrawingPane drawing={drawing} />,
  panel: <DrawingPanel project={project} drawing={drawing} />,
});
