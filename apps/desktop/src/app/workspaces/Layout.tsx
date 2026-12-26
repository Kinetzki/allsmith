import { Fragment, type ReactNode } from "react";

import { ProjectBrowser } from "../../features/panels";
import { AgentBanner } from "../AgentBanner";
import { ErrorBoundary } from "../ErrorBoundary";
import { RouterBanner } from "../RouterBanner";

/** All that belongs to a document. Each part is only drawn where the window has a place for it. */
export interface Contents {
  toolbar?: ReactNode;
  /** Below the documents of the open mode, such as the steps of a part. */
  tree?: ReactNode;
  main: ReactNode;
  panel?: ReactNode;
}

interface LayoutProps extends Omit<Contents, "main"> {
  /** What toolbar and panels are about. Nothing in them is left when that changes. */
  subject: string;
  children: ReactNode;
}

/** Tools on top, the documents of the open mode on the left, the panes in the middle, details on the right. */
export function Layout({ subject, toolbar, tree, panel, children }: LayoutProps) {
  return (
    <div className="ap-workspace">
      <div className="ap-toolbar">
        <Fragment key={subject}>{toolbar}</Fragment>
      </div>
      <aside className="ap-side ap-left" aria-label="Project and steps">
        <ErrorBoundary key={subject} area="The project panel">
          <ProjectBrowser />
          {tree}
        </ErrorBoundary>
      </aside>
      <main className="ap-main">
        <div className="ap-banners">
          <RouterBanner />
          <AgentBanner />
        </div>
        {children}
      </main>
      <aside className="ap-side ap-right" aria-label="Details">
        <ErrorBoundary key={subject} area="The details panel">
          {panel}
        </ErrorBoundary>
      </aside>
    </div>
  );
}
