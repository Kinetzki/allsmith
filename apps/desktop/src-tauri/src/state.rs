//! Keeps the open project, the settings and agent access in step with each other.

use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, Weak},
};

use allsmith_part_library::Library;
use allsmith_router_client::Router;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulator_client::Simulator;

use crate::{
    agent_access::{self, AgentKit, AgentProjects, AgentStatus, AppPort, KeyFile, MakeTools},
    events::Events,
    project::{Connect, ProjectInfo, Projects},
    settings::{FolderKind, Settings, SettingsFile},
};

const KEY_FILE: &str = "agent-key.txt";
/// Those below belong to the services of the system.
const LOWEST_PORT: u16 = 1024;

pub struct Desktop {
    pub projects: Arc<Projects>,
    pub settings: SettingsFile,
    /// The one that all projects use.
    pub library: Arc<dyn Library>,
    agent_tools: MakeTools,
    port: AppPort,
    applying_access: Mutex<()>,
}

impl Desktop {
    pub fn new(
        connect: Connect,
        library: Arc<dyn Library>,
        router: Arc<dyn Router>,
        simulator: Arc<dyn Simulator>,
        for_agents: AgentKit,
        settings: SettingsFile,
        events: Events,
    ) -> Arc<Self> {
        let projects = Arc::new(Projects::new(connect, router, simulator, Arc::clone(&events)));
        let AgentKit { make_tools: agent_tools, window } = for_agents;
        Arc::new_cyclic(|desktop| {
            let desk = Arc::new(AgentProjects::new(Weak::clone(desktop), window, events));
            let port = AppPort::new(Arc::clone(&projects), desk, KeyFile::new(settings.beside(KEY_FILE)));
            Self { projects, settings, library, agent_tools, port, applying_access: Mutex::new(()) }
        })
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

    pub fn reload_project(&self, discard_unsaved: bool) -> Result<ProjectInfo, SessionError> {
        let info = self.projects.reload(discard_unsaved)?.info();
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

    pub fn set_agent_port(&self, enabled: bool) -> Result<AgentStatus, SessionError> {
        let saved = if enabled {
            self.settings.update(|settings| settings.agent_port.enabled = true).map(drop)
        } else {
            self.settings.withdraw_agent_port()
        };
        self.apply_agent_setting();
        saved.map(|()| self.agent_status())
    }

    /// Apart from the switch, so that neither takes the other back when both are changed at once.
    pub fn set_agent_port_number(&self, number: u32) -> Result<AgentStatus, SessionError> {
        let number = u16::try_from(number).ok().filter(|number| *number >= LOWEST_PORT).ok_or_else(|| {
            let message = format!("the number of the port must be from {LOWEST_PORT} to {}", u16::MAX);
            SessionError::new(ErrorCode::InvalidArgs, message)
        })?;
        self.settings.update(|settings| settings.agent_port.number = number)?;
        self.apply_agent_setting();
        Ok(self.agent_status())
    }

    pub fn renew_agent_key(&self) -> Result<AgentStatus, SessionError> {
        self.port.renew_key()?;
        Ok(self.agent_status())
    }

    /// `None` stands for the usual folder, or for none at all where nothing is usual.
    pub fn use_folder(&self, kind: FolderKind, folder: Option<PathBuf>) -> Result<Settings, SessionError> {
        let settings = self.settings.update(|settings| match kind {
            FolderKind::Library => settings.folders.library = folder.clone(),
            FolderKind::Shapes => settings.folders.shapes = folder.clone(),
            FolderKind::AgentProjects => settings.agent_projects = folder.clone(),
        })?;
        self.library.look_in(&settings.folders);
        Ok(settings)
    }

    pub fn agent_status(&self) -> AgentStatus {
        agent_access::status(&self.settings.get(), self.projects.current().as_deref(), &self.port)
    }

    /// One at a time, and with the setting read inside. Otherwise a project that opens while the
    /// user switches access off could end up letting agents in.
    pub fn apply_agent_setting(&self) {
        let _turn = self.applying_access.lock().unwrap_or_else(PoisonError::into_inner);
        let Settings { agent_access: is_allowed, agent_port, .. } = self.settings.get();
        if let Some(project) = self.projects.current() {
            // First, because closing the channel waits for whatever an agent is still running.
            project.session.admit_agents(is_allowed);
            if is_allowed {
                project.agents.start(&self.agent_tools, &project);
            } else {
                project.jobs.stop_for_agents();
                project.agents.stop();
                project.simulations.stop_for_agents();
            }
        }
        self.port.apply((is_allowed && agent_port.enabled).then_some(agent_port.number));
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
