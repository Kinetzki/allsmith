import { ProjectPartPane, ProjectPartPanel, ProjectPartToolbar } from "../../features/library";
import type { LibraryItem, Project } from "../../shared/contract";
import { informAdded } from "../exchange";
import { complain } from "../shell";
import { Layout } from "./Layout";

/** A symbol or footprint that the project uses. */
export function ProjectPartWorkspace({ project, item }: { project: Project; item: LibraryItem }) {
  const shown = { project, item, onFailure: complain };
  return (
    <Layout
      toolbar={<ProjectPartToolbar {...shown} onAdded={informAdded} />}
      main={<ProjectPartPane {...shown} />}
      panel={<ProjectPartPanel {...shown} />}
    />
  );
}
