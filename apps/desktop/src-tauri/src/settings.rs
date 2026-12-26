//! Preferences kept in the app's config folder, outside any project.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use allsmith_part_library::Folders;
use allsmith_session::{ErrorCode, SessionError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::config_file;

const MAX_RECENT: usize = 10;
/// Registered for nothing (A260).
const USUAL_PORT: u16 = 46464;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export, export_to = "desktop/")]
pub struct Settings {
    pub theme: Theme,
    /// Off until the user switches it on.
    pub agent_access: bool,
    pub agent_port: PortChoice,
    /// Where agents may create projects, and open those that are there. None until the user chooses one.
    pub agent_projects: Option<PathBuf>,
    /// Project folders, most recent first.
    pub recent: Vec<String>,
    pub folders: Folders,
}

/// The port over which programs reach the app. It is open only while agents are let in as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export, export_to = "desktop/")]
pub struct PortChoice {
    /// Off until the user switches it on.
    pub enabled: bool,
    pub number: u16,
}

impl Default for PortChoice {
    fn default() -> Self {
        Self { enabled: false, number: USUAL_PORT }
    }
}

/// Which of the folders outside every project is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum FolderKind {
    /// The user's own library.
    Library,
    /// KiCad's 3D shapes.
    Shapes,
    /// The projects of agents.
    AgentProjects,
}

pub struct SettingsFile {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsFile {
    /// Unreadable settings fall back to the defaults, which keep agent access off.
    pub fn load(path: PathBuf) -> Self {
        let current = match read(&path) {
            Ok(settings) => settings,
            Err(cause) => {
                tracing::warn!(%cause, "the settings could not be read, using the defaults");
                Settings::default()
            }
        };
        Self { path, current: Mutex::new(current) }
    }

    pub fn get(&self) -> Settings {
        self.lock().clone()
    }

    /// Where another file of the app belongs.
    pub fn beside(&self, name: &str) -> PathBuf {
        self.path.with_file_name(name)
    }

    /// Nothing changes, in memory or on disk, unless the new settings were written.
    pub fn update(&self, change: impl Fn(&mut Settings)) -> Result<Settings, SessionError> {
        let mut current = self.lock();
        let mut next = current.clone();
        change(&mut next);
        if next != *current {
            self.write_down(&current, change).map_err(|cause| not_saved(&cause, "the settings could not be saved"))?;
            *current = next.clone();
        }
        Ok(next)
    }

    pub fn withdraw_agent_access(&self) -> Result<(), SessionError> {
        const MESSAGE: &str =
            "agents are locked out now, but this could not be saved, so the next start lets them in again";
        self.withdraw(|settings| settings.agent_access = false, MESSAGE)
    }

    pub fn withdraw_agent_port(&self) -> Result<(), SessionError> {
        const MESSAGE: &str = "the port is closed now, but this could not be saved, so the next start opens it again";
        self.withdraw(|settings| settings.agent_port.enabled = false, MESSAGE)
    }

    /// Holds for the rest of this run even when it cannot be written down.
    fn withdraw(&self, change: impl Fn(&mut Settings), message: &str) -> Result<(), SessionError> {
        let mut current = self.lock();
        change(&mut current);
        self.write_down(&current, change).map_err(|cause| not_saved(&cause, message))
    }

    /// Changes the file as it is now, because another window may have written it since. Writing down
    /// all that this window knows could let agents in again that were locked out there.
    fn write_down(&self, current: &Settings, change: impl Fn(&mut Settings)) -> io::Result<()> {
        let mut saved = read(&self.path).unwrap_or_else(|cause| {
            tracing::warn!(%cause, "the settings could not be read again, replacing them with those of this window");
            current.clone()
        });
        change(&mut saved);
        config_file::replace(&self.path, &serde_json::to_vec_pretty(&saved)?)
    }

    pub fn remember_project(&self, folder: &Path) -> Result<Settings, SessionError> {
        let folder = folder.to_string_lossy().into_owned();
        self.update(|settings| {
            settings.recent.retain(|known| *known != folder);
            settings.recent.insert(0, folder.clone());
            settings.recent.truncate(MAX_RECENT);
        })
    }

    pub fn forget_project(&self, folder: &str) -> Result<Settings, SessionError> {
        self.update(|settings| settings.recent.retain(|known| known != folder))
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn not_saved(cause: &io::Error, message: &str) -> SessionError {
    tracing::error!(%cause, "the settings could not be saved");
    SessionError::new(ErrorCode::SaveFailed, message)
}

fn read(path: &Path) -> io::Result<Settings> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(cause) => Err(cause),
    }
}

pub mod commands {
    use std::sync::Arc;

    use allsmith_session::SessionError;
    use tauri::{AppHandle, Runtime, State};

    use super::{FolderKind, Settings, Theme};
    use crate::{background, dialogs, state::Desktop};

    #[tauri::command]
    pub fn settings_get(desktop: State<'_, Arc<Desktop>>) -> Settings {
        desktop.settings.get()
    }

    #[tauri::command]
    pub async fn settings_set_theme(desktop: State<'_, Arc<Desktop>>, theme: Theme) -> Result<Settings, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.settings.update(|settings| settings.theme = theme)).await
    }

    #[tauri::command]
    pub async fn settings_forget_project(
        desktop: State<'_, Arc<Desktop>>,
        folder: String,
    ) -> Result<Settings, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.settings.forget_project(&folder)).await
    }

    /// Asks for the folder. `None` when the user has cancelled.
    #[tauri::command]
    pub async fn settings_choose_folder<R: Runtime>(
        app: AppHandle<R>,
        desktop: State<'_, Arc<Desktop>>,
        kind: FolderKind,
    ) -> Result<Option<Settings>, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || {
            let folder = dialogs::pick_library_folder(&app, kind)?;
            folder.map(|folder| desktop.use_folder(kind, Some(folder))).transpose()
        })
        .await
    }

    /// Back to where the folder is without a choice.
    #[tauri::command]
    pub async fn settings_usual_folder(
        desktop: State<'_, Arc<Desktop>>,
        kind: FolderKind,
    ) -> Result<Settings, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.use_folder(kind, None)).await
    }
}
