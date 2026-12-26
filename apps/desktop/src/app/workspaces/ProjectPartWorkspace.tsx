import { ProjectPartPane, ProjectPartPanel, ProjectPartToolbar } from "../../features/library";
import type { LibraryItem, Project } from "../../shared/contract";
import { informAdded } from "../exchange";
import { complain } from "../shell";
import type { Contents } from "./Layout";

/** A symbol or footprint that the project uses. */
export function projectPartContents(project: Project, item: LibraryItem): Contents {
  const shown = { project, item, onFailure: complain };
  return {
    toolbar: <ProjectPartToolbar {...shown} onAdded={informAdded} />,
    main: <ProjectPartPane {...shown} />,
    panel: <ProjectPartPanel {...shown} />,
  };
}
