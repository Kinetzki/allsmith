import type { MouseEvent, ReactNode } from "react";

import type { FolderKind, OwnLibrary, Settings } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useReply } from "../../../shared/state/useReply";
import { Button, ErrorNote, SkippedFiles, useAction } from "../../../shared/ui";

interface FolderSettingsProps {
  settings: Settings;
  onSettings(settings: Settings): void;
}

/** The folders outside every project: the user's own library, the shapes that KiCad brings, and where agents make projects. */
export function FolderSettings({ settings, onSettings }: FolderSettingsProps) {
  const { folders } = settings;
  const question = folders.library ?? "";
  const reply = useReply(question, () => backend.library.own());
  const own = reply?.question === question ? reply : undefined;
  return (
    <>
      <FolderSetting
        kind="library"
        title="Own library"
        chosen={folders.library}
        usual={own?.value ? usualFolder(own.value) : ""}
        onSettings={onSettings}
      >
        <p>
          Symbols and footprints that you keep for other projects. KiCad can use the folder, too.
          {own?.value && !own.value.exists && " It is made when you add the first part."}
        </p>
        {own?.value && <SkippedFiles skipped={own.value.skipped} />}
        {own?.failure && <ErrorNote>{own.failure.message}</ErrorNote>}
      </FolderSetting>
      <FolderSetting
        kind="shapes"
        title="3D shapes of KiCad"
        chosen={folders.shapes}
        usual="Where KiCad is installed"
        onSettings={onSettings}
      >
        <p>Components on boards get their shapes from here. KiCad calls the folder 3dmodels.</p>
      </FolderSetting>
      <FolderSetting
        kind="agent_projects"
        title="Projects of agents"
        chosen={settings.agent_projects}
        usual="No folder, so agents cannot create projects"
        giveUp="Use no folder"
        onSettings={onSettings}
      >
        <p>
          Agents that reach allsmith over its port can create projects in this folder and open the ones in it. Apart
          from these they can open only what was open here before, and nothing while you have unsaved changes.
        </p>
      </FolderSetting>
    </>
  );
}

interface FolderSettingProps {
  kind: FolderKind;
  title: string;
  /** Nothing as long as it is the usual folder. */
  chosen: string | null;
  usual: string;
  /** What the button says that takes the choice back. */
  giveUp?: string;
  onSettings(settings: Settings): void;
  children: ReactNode;
}

function FolderSetting({
  kind,
  title,
  chosen,
  usual,
  giveUp = "Use the usual folder",
  onSettings,
  children,
}: FolderSettingProps) {
  const { busy, failure, run } = useAction();
  const change = (ask: (kind: FolderKind) => Promise<Settings | null>) =>
    void run(async () => {
      const settings = await ask(kind);
      if (settings) onSettings(settings);
    });
  return (
    <fieldset className="pn-setting">
      <legend>{title}</legend>
      <p className="pn-folder">{chosen ?? usual}</p>
      {children}
      <div className="pn-folder-choice">
        <Button disabled={busy} onClick={() => change(backend.settings.chooseFolder)}>
          Choose…
        </Button>
        {chosen !== null && (
          <Button
            disabled={busy}
            onClick={(event) => {
              focusFirst(event);
              change(backend.settings.usualFolder);
            }}
          >
            {giveUp}
          </Button>
        )}
      </div>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </fieldset>
  );
}

const usualFolder = ({ folder }: OwnLibrary) => folder ?? "There is no folder for documents. Choose another one.";

/** The button is about to go away, and with it the focus. */
const focusFirst = ({ currentTarget }: MouseEvent) => currentTarget.parentElement?.querySelector("button")?.focus();
