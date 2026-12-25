import type { DisplayUnits, Settings, Theme } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { apply, useProject } from "../../../shared/state/session";
import { Button, Dialog, ErrorNote, Select, useAction } from "../../../shared/ui";
import { AgentSettings } from "./AgentSettings";
import { FolderSettings } from "./FolderSettings";

interface SettingsDialogProps {
  settings: Settings;
  onSettings(settings: Settings): void;
  onClose(): void;
}

const THEMES: { value: Theme; label: string }[] = [
  { value: "system", label: "Same as Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const UNITS: { value: DisplayUnits; label: string }[] = [
  { value: "millimeters", label: "Millimetres" },
  { value: "inches", label: "Inches" },
];

export function SettingsDialog({ settings, onSettings, onClose }: SettingsDialogProps) {
  const project = useProject();
  const { failure, run } = useAction();
  return (
    <Dialog
      title="Settings"
      onCancel={onClose}
      actions={
        <Button variant="primary" onClick={onClose}>
          Done
        </Button>
      }
    >
      <Select
        label="Appearance"
        value={settings.theme}
        options={THEMES}
        onChange={(theme) => void run(async () => onSettings(await backend.settings.setTheme(theme)))}
      />
      {project && (
        <Select
          label="Units"
          value={project.units}
          options={UNITS}
          hint="Saved with the project. The model itself does not change."
          onChange={(units) => void run(() => apply([{ type: "set_units", units }]))}
        />
      )}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <FolderSettings folders={settings.folders} onSettings={onSettings} />
      <AgentSettings onEnabled={(enabled) => onSettings({ ...settings, agent_access: enabled })} />
    </Dialog>
  );
}
