import { Icon } from "../shared/icons/Icon";
import { Button, ErrorNote, IconButton, oncePerDoubleClick } from "../shared/ui";
import { openKicadInNewProject } from "./exchange";
import { createProject, forgetRecent, openProject, openRecent } from "./projects";
import { useShell } from "./shell";

export function StartScreen({ isOpening }: { isOpening: boolean }) {
  const recent = useShell((state) => state.settings?.recent) ?? [];
  const failed = useShell((state) => state.failedRecent);
  const isSwitching = useShell((state) => state.isSwitching);
  if (isOpening) return <p className="ap-start ap-nothing">Opening the project…</p>;
  return (
    <main className="ap-start">
      <div className="ap-start-content">
        <h1>allsmith</h1>
        <p>A project is a folder with your parts, assemblies, drawings, circuits and boards.</p>
        <div className="ap-start-actions">
          <Button variant="primary" icon="insert" onClick={() => void createProject()}>
            New project…
          </Button>
          <Button icon="folder" onClick={() => void openProject()}>
            Open project…
          </Button>
          <Button icon="board" onClick={() => void openKicadInNewProject()}>
            Open KiCad project…
          </Button>
          <p role="status">{isSwitching && "Opening the project…"}</p>
        </div>
        {recent.length > 0 && (
          <section aria-label="Recent projects">
            <h2>Recent projects</h2>
            <ul className="ap-recent">
              {recent.map((folder) => (
                <li key={folder}>
                  <div className="ap-recent-line">
                    <button type="button" onClick={() => void openRecent(folder)}>
                      <Icon name="folder" />
                      <span className="ap-recent-name">{nameOf(folder)}</span>
                      <span className="ap-recent-path">{folder}</span>
                    </button>
                    <IconButton
                      icon="close"
                      label={`Remove ${nameOf(folder)} from the list`}
                      onClick={oncePerDoubleClick(() => void forgetRecent(folder))}
                    />
                  </div>
                  {failed?.folder === folder && <ErrorNote>{failed.failure.message}</ErrorNote>}
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </main>
  );
}

const nameOf = (folder: string) => folder.split(/[\\/]/).filter(Boolean).at(-1) ?? folder;
