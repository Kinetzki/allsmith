//! Keeps the open project, the settings and agent access in step with each other.

use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use allsmith_part_library::Library;
use allsmith_router_client::Router;
use allsmith_session::{ErrorCode, SessionError};

use crate::{
    agent_access::{self, AgentStatus, Listen},
    events::Events,
    project::{Connect, ProjectInfo, Projects},
    settings::{FolderKind, Settings, SettingsFile},
};

pub struct Desktop {
    pub projects: Projects,
    pub settings: SettingsFile,
    /// The one that all projects use.
    pub library: Arc<dyn Library>,
    listen: Listen,
    applying_access: Mutex<()>,
}

impl Desktop {
    pub fn new(
        connect: Connect,
        library: Arc<dyn Library>,
        router: Arc<dyn Router>,
        listen: Listen,
        settings: SettingsFile,
        events: Events,
    ) -> Self {
        let projects = Projects::new(connect, router, events);
        Self { projects, settings, library, listen, applying_access: Mutex::new(()) }
    }

    /// The only place that creates a project folder.
    pub fn create_project(&self, folder: &Path, discard_unsaved: bool) -> Result<ProjectInfo, SessionError> {
        self.projects.refuse_to_lose_work(discard_unsaved)?;
        std::fs::create_dir(folder).map_err(|cause| while_creating(&cause))?;
        self.open_project(folder, discard_unsaved)
    }

    pub fn open_project(&self, folder: &Path, discard_unsaved: bool) -> Result<ProjectInfo, SessionError> {
        let info = self.projects.open(folder, discard_unsaved)?.info();
        self.apply_agent_setting();
        if let Err(cause) = self.settings.remember_project(folder) {
            tracing::warn!(%cause, "the project was opened but not added to the recent list");
        }
        Ok(info)
    }

    pub fn reload_project(&self) -> Result<ProjectInfo, SessionError> {
        let info = self.projects.reload()?.info();
        self.apply_agent_setting();
        Ok(info)
    }

    pub fn set_agent_access(&self, enabled: bool) -> Result<AgentStatus, SessionError> {
        let saved = if enabled {
            self.settings.update(|settings| settings.agent_access = true).map(drop)
        } else {
            self.settings.withdraw_agent_access()
        };
        self.apply_agent_setting();
        saved.map(|()| self.agent_status())
    }

    /// `None` stands for the usual folder.
    pub fn use_folder(&self, kind: FolderKind, folder: Option<PathBuf>) -> Result<Settings, SessionError> {
        let settings = self.settings.update(|settings| match kind {
            FolderKind::Library => settings.folders.library = folder.clone(),
            FolderKind::Shapes => settings.folders.shapes = folder.clone(),
        })?;
        self.library.look_in(&settings.folders);
        Ok(settings)
    }

    pub fn agent_status(&self) -> AgentStatus {
        agent_access::status(self.settings.get().agent_access, self.projects.current().as_deref())
    }

    /// One at a time, and with the setting read inside. Otherwise a project that opens while the
    /// user switches access off could end up letting agents in.
    fn apply_agent_setting(&self) {
        let _turn = self.applying_access.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(project) = self.projects.current() else { return };
        let is_allowed = self.settings.get().agent_access;
        // First, because closing the channel waits for whatever an agent is still running.
        project.session.admit_agents(is_allowed);
        if is_allowed {
            project.agents.start(&self.listen, &project);
        } else {
            project.jobs.stop_for_agents();
            project.agents.stop();
        }
    }
}

fn while_creating(error: &io::Error) -> SessionError {
    let (code, message) = match error.kind() {
        io::ErrorKind::AlreadyExists => (ErrorCode::FileExists, "something with that name already exists there"),
        io::ErrorKind::NotFound => (ErrorCode::NotFound, "the place for the new project no longer exists"),
        _ => (ErrorCode::SaveFailed, "the project folder could not be created"),
    };
    tracing::warn!(%error, "a project folder could not be created");
    SessionError::new(code, message)
}
