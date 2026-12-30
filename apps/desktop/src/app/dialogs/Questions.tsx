import { KicadReport, LeftOutReport, SettingsDialog } from "../../features/panels";
import type { Settings } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { ErrorBoundary } from "../ErrorBoundary";
import { attempt, closeQuestion, type Question, shell, useShell } from "../shell";
import { BoardProblemsDialog } from "./BoardProblemsDialog";
import { BoardsDialog } from "./BoardsDialog";
import { ExternalChangeDialog } from "./ExternalChangeDialog";
import { FolderRefusedDialog } from "./FolderRefusedDialog";
import { JlcpcbDialog } from "./JlcpcbDialog";
import { JlcpcbPartsDialog } from "./JlcpcbPartsDialog";
import { PartsDialog } from "./PartsDialog";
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
    case "kicad_remarks":
      return <KicadReport remarks={question.remarks} onClose={closeQuestion} />;
    case "left_out_of_parts":
      return (
        <LeftOutReport
          title="The parts are in the project, with these remarks"
          leftOut={question.left_out}
          onClose={closeQuestion}
        />
      );
    case "left_out_for_kicad":
      return (
        <LeftOutReport
          title="The KiCad project is saved, with these remarks"
          heading="KiCad has no place for these things"
          note={`They are still in your project here. The KiCad project is in ${question.path}.`}
          leftOut={question.left_out}
          onClose={closeQuestion}
        />
      );
    case "models_left_out":
      return (
        <LeftOutReport
          title="The part has come without its simulation model"
          note="allsmith cannot use these. You can give the part another model in its details."
          leftOut={question.left_out}
          onClose={closeQuestion}
        />
      );
    case "folder_refused":
      return <FolderRefusedDialog question={question} />;
    case "board_problems":
      return <BoardProblemsDialog question={question} />;
    case "parts_to_export":
      return <PartsDialog question={question} />;
    case "boards_to_export":
      return <BoardsDialog question={question} />;
    case "parts_for_jlcpcb":
      return (
        <JlcpcbPartsDialog
          board={question.board}
          kinds={question.kinds}
          title="Which parts should JLCPCB solder?"
          action="Export…"
          onClose={closeQuestion}
          onKept={() => void question.goOn()}
        />
      );
    case "files_for_jlcpcb":
      return <JlcpcbDialog question={question} />;
    case "settings":
      return settings && <SettingsDialog settings={settings} onSettings={onSettings} onClose={closeQuestion} />;
  }
}

/** The switch for agents may have changed, so what it does right now is asked again. */
function onSettings(settings: Settings): void {
  shell.set({ settings });
  void attempt(async () => shell.set({ agents: await backend.agent.status() }));
}
