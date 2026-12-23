import { SettingsDialog } from "../../features/panels";
import type { Settings } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { ErrorBoundary } from "../ErrorBoundary";
import { attempt, closeQuestion, type Question, shell, useShell } from "../shell";
import { ExternalChangeDialog } from "./ExternalChangeDialog";
import { RecoveryDialog } from "./RecoveryDialog";
import { RestoreOverChangesDialog } from "./RestoreOverChangesDialog";
import { UnsavedDialog } from "./UnsavedDialog";

export function Questions() {
  const question = useShell((state) => state.question);
  return (
    <ErrorBoundary key={question?.type} area="The dialog">
      {question && <Asked question={question} />}
    </ErrorBoundary>
  );
}

function Asked({ question }: { question: Question }) {
  const settings = useShell((state) => state.settings);
  switch (question.type) {
    case "unsaved":
      return <UnsavedDialog question={question} />;
    case "recovery":
      return <RecoveryDialog saveAfter={question.saveAfter} />;
    case "restore_over_changes":
      return <RestoreOverChangesDialog files={question.files} saveAfter={question.saveAfter} />;
    case "external_change":
      return <ExternalChangeDialog files={question.files} />;
    case "settings":
      return settings && <SettingsDialog settings={settings} onSettings={onSettings} onClose={closeQuestion} />;
  }
}

/** The switch for agents may have changed, so what it does right now is asked again. */
function onSettings(settings: Settings): void {
  shell.set({ settings });
  void attempt(async () => shell.set({ agents: await backend.agent.status() }));
}
