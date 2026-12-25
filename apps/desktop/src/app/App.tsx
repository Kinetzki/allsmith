import "./app.css";

import type { MouseEvent } from "react";

import { LibraryWindow } from "../features/library";
import { useSession } from "../shared/state/session";
import { isTyping } from "../shared/ui";
import { Questions } from "./dialogs/Questions";
import { ErrorBoundary } from "./ErrorBoundary";
import { MenuBar } from "./MenuBar";
import { NoticeBar } from "./NoticeBar";
import { ask, useShell } from "./shell";
import { StartScreen } from "./StartScreen";
import { StatusBar } from "./StatusBar";
import { useBackendEvents } from "./useBackendEvents";
import { useTheme } from "./useTheme";
import { Workspace } from "./Workspace";

/** The browser's menu offers to go back and to reload. In development it stays, as the way to the inspector. */
function hideBrowserMenu(event: MouseEvent): void {
  if (!import.meta.env.DEV && !isTyping(event.target)) event.preventDefault();
}

export function App() {
  const settings = useShell((state) => state.settings);
  const project = useSession((state) => state.project);
  const snapshot = useSession((state) => state.snapshot);
  useBackendEvents();
  useTheme(settings?.theme);
  return (
    <div className="ap-window" onContextMenu={hideBrowserMenu}>
      <ErrorBoundary area="The menu bar">
        <MenuBar />
      </ErrorBoundary>
      <ErrorBoundary area="The message bar">
        <NoticeBar />
      </ErrorBoundary>
      <ErrorBoundary key={project?.folder} area="The window">
        {snapshot ? <Workspace snapshot={snapshot} /> : <StartScreen isOpening={project !== null} />}
      </ErrorBoundary>
      <ErrorBoundary area="The status bar">{snapshot && <StatusBar />}</ErrorBoundary>
      <ErrorBoundary area="The library">
        <LibraryWindow onLeftOut={(left_out) => ask({ type: "left_out_of_parts", left_out })} />
      </ErrorBoundary>
      <Questions />
    </div>
  );
}
