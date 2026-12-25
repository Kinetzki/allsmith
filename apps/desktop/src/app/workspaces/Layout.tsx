import type { ReactNode } from "react";

import { ProjectBrowser } from "../../features/panels";
import { AgentBanner } from "../AgentBanner";
import { ErrorBoundary } from "../ErrorBoundary";
import { RouterBanner } from "../RouterBanner";

interface LayoutProps {
  toolbar?: ReactNode;
  /** Below the project, such as the steps of a part. */
  tree?: ReactNode;
  main: ReactNode;
  panel?: ReactNode;
}

/** Tools on top, the project on the left, the open document in the middle, its details on the right. */
export function Layout({ toolbar, tree, main, panel }: LayoutProps) {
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
        <div className="ap-banners">
          <RouterBanner />
          <AgentBanner />
        </div>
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
