import type { Circuit, Page, Project, SceneRequest } from "../../../shared/contract";

/** The page that is open, with everything it takes to know what stands on it. */
export interface OpenPage {
  project: Project;
  circuit: Circuit;
  page: Page;
}

/** What the app calls it. */
export const requestFor = ({ circuit, page }: Pick<OpenPage, "circuit" | "page">): SceneRequest => ({
  type: "page",
  circuit: circuit.id,
  page: page.id,
});

/** Distance of the points on which everything on a page lies, in millimetres. KiCad's as well (A190). */
export const GRID = 1.27;
