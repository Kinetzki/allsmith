import { HistoryControls } from "../features/panels";
import { Icon } from "../shared/icons/Icon";
import { redo, undo, useSession } from "../shared/state/session";
import { clearSelection } from "../shared/state/selection";
import { endTask, useDocument, workspace } from "../shared/state/workspace";
import { IconButton, Menu, type MenuEntry, useShortcuts } from "../shared/ui";
import { exportModel, importFile } from "./exchange";
import { closeProject, closeWindow, createProject, openProject, saveProject } from "./projects";
import { ask, attempt, useShell } from "./shell";

const SEPARATOR: MenuEntry = { type: "separator" };

export function MenuBar() {
  const snapshot = useSession((state) => state.snapshot);
  const isOpen = snapshot !== null;
  const run = (work: () => Promise<unknown>) => void attempt(work);

  useShortcuts({
    "ctrl+n": () => void createProject(),
    "ctrl+o": () => void openProject(),
    "ctrl+s": () => void (isOpen && saveProject()),
    "ctrl+z": () => (snapshot?.undo ? run(undo) : false),
    "ctrl+y": () => (snapshot?.redo ? run(redo) : false),
    "ctrl+shift+z": () => (snapshot?.redo ? run(redo) : false),
    Escape: () => {
      const { document, task } = workspace.get();
      // Sketches and drawings step back through their own tools first.
      if (task.type === "sketch" || document?.type === "drawing") return false;
      if (task.type !== "none") endTask();
      else clearSelection();
    },
  });

  return (
    <header className="ap-menubar">
      <FileMenu isOpen={isOpen} />
      {isOpen && (
        <>
          <Menu
            label="Edit"
            accessibleName="Edit"
            entries={[
              {
                type: "item",
                label: snapshot.undo ? `Undo ${snapshot.undo.label}` : "Undo",
                shortcut: "Ctrl+Z",
                disabled: !snapshot.undo,
                run: () => run(undo),
              },
              {
                type: "item",
                label: snapshot.redo ? `Redo ${snapshot.redo.label}` : "Redo",
                shortcut: "Ctrl+Y",
                disabled: !snapshot.redo,
                run: () => run(redo),
              },
            ]}
          />
          <IconButton
            icon="save"
            label={snapshot.dirty ? "Save" : "Saved"}
            shortcut="Ctrl+S"
            disabled={!snapshot.dirty}
            onClick={() => void saveProject()}
          />
          <HistoryControls run={run} />
          <p className="ap-title">
            {snapshot.project.name}
            {snapshot.dirty && <span className="ap-dirty" title="Unsaved changes" />}
          </p>
        </>
      )}
      <div className="ap-push" />
      {isOpen && <AgentChip />}
      <IconButton icon="settings" label="Settings" onClick={() => ask({ type: "settings" })} />
    </header>
  );
}

function FileMenu({ isOpen }: { isOpen: boolean }) {
  const document = useDocument();
  const model = document && document.type !== "drawing" ? document : undefined;
  const part = document?.type === "part" ? document.id : undefined;
  const entries: MenuEntry[] = [
    { type: "item", label: "New project…", shortcut: "Ctrl+N", run: () => void createProject() },
    { type: "item", label: "Open project…", shortcut: "Ctrl+O", run: () => void openProject() },
    { type: "item", label: "Save", shortcut: "Ctrl+S", disabled: !isOpen, run: () => void saveProject() },
    SEPARATOR,
    { type: "item", label: "Import STEP as a new part…", disabled: !isOpen, run: () => void importFile(null) },
    { type: "item", label: "Import STEP into this part…", disabled: !part, run: () => void (part && importFile(part)) },
    { type: "item", label: "Export STEP…", disabled: !model, run: () => void (model && exportModel(model, "step")) },
    { type: "item", label: "Export STL…", disabled: !model, run: () => void (model && exportModel(model, "stl")) },
    SEPARATOR,
    { type: "item", label: "Close project", disabled: !isOpen, run: () => void closeProject() },
    { type: "item", label: "Exit", run: () => void closeWindow() },
  ];
  return <Menu label="File" accessibleName="File" entries={entries} />;
}

/** Visible as long as agents are let in, so that the user never forgets it. */
function AgentChip() {
  const agents = useShell((state) => state.agents);
  if (!agents?.enabled) return null;
  return (
    <button
      type="button"
      className={agents.listening ? "ap-agent-chip" : "ap-agent-chip ap-agent-chip-failed"}
      title={agents.error ?? "Agents on this computer can read and change this project. Click for settings."}
      onClick={() => ask({ type: "settings" })}
    >
      <Icon name="agent" size={14} />
      {agents.listening ? "Agent access is on" : "Agent access failed"}
    </button>
  );
}
