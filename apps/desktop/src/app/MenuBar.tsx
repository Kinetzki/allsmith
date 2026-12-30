import { HistoryControls, ModeTabs } from "../features/panels";
import { Icon } from "../shared/icons/Icon";
import { panesIn } from "../shared/model/paneLayout";
import { clearItems } from "../shared/state/itemSelection";
import { clearSelection } from "../shared/state/selection";
import { redo, undo, useSession } from "../shared/state/session";
import {
  type DocumentRef,
  endTask,
  MOST_PANES,
  splitView,
  useDocument,
  usePaneLayout,
  workspace,
} from "../shared/state/workspace";
import { IconButton, Menu, type MenuEntry, useShortcuts } from "../shared/ui";
import { exportFactoryFiles, exportForJlcpcb } from "./boardFiles";
import {
  exportModel,
  exportSchematic,
  exportSelected,
  importFile,
  modelOf,
  openKicadProject,
  saveAsKicad,
} from "./exchange";
import { closeProject, closeWindow, createProject, openProject, saveProject } from "./projects";
import { ask, attempt, type BoardFormat, type PartFormat, useShell } from "./shell";

const SEPARATOR: MenuEntry = { type: "separator" };

/** Documents where Escape goes back through their own tools first, as in a sketch. */
const STEPS_BACK_ITSELF = new Set<DocumentRef["type"]>(["drawing", "circuit", "board"]);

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
      if (task.type === "sketch" || (document && STEPS_BACK_ITSELF.has(document.type))) return false;
      if (task.type !== "none") return endTask();
      clearSelection();
      clearItems();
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
          <ModeTabs />
          <SplitButtons />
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
  const model = document && modelOf(document);
  const part = document?.type === "part" ? document.id : undefined;
  const board = document?.type === "board" ? document.id : undefined;
  const circuit = document?.type === "circuit" ? document.id : undefined;
  const electronics = document?.type === "circuit" || document?.type === "board" ? document : undefined;
  const hasParts = useSession((state) => (state.snapshot?.project.parts.length ?? 0) > 0);
  const hasBoards = useSession((state) => (state.snapshot?.project.boards.length ?? 0) > 0);
  const exportSeveral = (format: BoardFormat) => ask({ type: "boards_to_export", format });
  const exportParts = (format: PartFormat) => ask({ type: "parts_to_export", format });
  const entries: MenuEntry[] = [
    { type: "item", label: "New project…", shortcut: "Ctrl+N", run: () => void createProject() },
    { type: "item", label: "Open project…", shortcut: "Ctrl+O", run: () => void openProject() },
    { type: "item", label: "Save", shortcut: "Ctrl+S", disabled: !isOpen, run: () => void saveProject() },
    SEPARATOR,
    { type: "item", label: "Import STEP as a new part…", disabled: !isOpen, run: () => void importFile(null) },
    { type: "item", label: "Import STEP into this part…", disabled: !part, run: () => void (part && importFile(part)) },
    { type: "item", label: "Import KiCad project…", disabled: !isOpen, run: () => void openKicadProject() },
    { type: "item", label: "Export STEP…", disabled: !model, run: () => void (model && exportModel(model, "step")) },
    { type: "item", label: "Export STL…", disabled: !model, run: () => void (model && exportModel(model, "stl")) },
    { type: "item", label: "Export cutting file…", disabled: !part, run: () => void (part && exportSelected(part)) },
    { type: "item", label: "Export parts as STL files…", disabled: !hasParts, run: () => exportParts("stl") },
    { type: "item", label: "Export parts as a 3MF file…", disabled: !hasParts, run: () => exportParts("3mf") },
    {
      type: "item",
      label: "Export schematic as PDF…",
      disabled: !circuit,
      run: () => void (circuit && exportSchematic(circuit)),
    },
    { type: "item", label: "Export factory files…", disabled: !board, run: () => void (board && exportFactoryFiles(board)) },
    { type: "item", label: "Export for JLCPCB…", disabled: !board, run: () => void (board && exportForJlcpcb(board)) },
    {
      type: "item",
      label: "Export boards as factory files…",
      disabled: !hasBoards,
      run: () => exportSeveral("fabrication"),
    },
    { type: "item", label: "Export boards for JLCPCB…", disabled: !hasBoards, run: () => exportSeveral("jlcpcb") },
    {
      type: "item",
      label: "Save as KiCad project…",
      disabled: !electronics,
      run: () => void (electronics && saveAsKicad(electronics)),
    },
    SEPARATOR,
    { type: "item", label: "Close project", disabled: !isOpen, run: () => void closeProject() },
    { type: "item", label: "Exit", run: () => void closeWindow() },
  ];
  return <Menu label="File" accessibleName="File" entries={entries} />;
}

function SplitButtons() {
  const isFull = panesIn(usePaneLayout()).length >= MOST_PANES;
  return (
    <>
      <IconButton
        icon="split_right"
        label="Split the view to the right"
        disabled={isFull}
        onClick={() => splitView("row")}
      />
      <IconButton
        icon="split_down"
        label="Split the view downwards"
        disabled={isFull}
        onClick={() => splitView("column")}
      />
    </>
  );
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
