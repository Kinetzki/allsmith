//! Which project is open: opening, closing, saving and recovering it.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, RwLock, Weak},
    time::{Duration, Instant},
};

use allsmith_project_store::ProjectRepository;
use allsmith_router_client::Router;
use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::{ErrorCode, HostMode, Recovery, Session, SessionDeps, SessionError};
use allsmith_simulation_jobs::SimulationJobs;
use allsmith_simulator_client::Simulator;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    agent_access::AgentChannel,
    events::{Event, Events},
    simulation::PickedFiles,
    snapshots::Shown,
};

const RELEASE_WAIT: Duration = Duration::from_secs(2);

/// Reaches the storage and geometry of a project folder.
pub type Connect = Box<dyn Fn(&Path) -> Result<SessionDeps, SessionError> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct ProjectInfo {
    pub folder: String,
    pub recovery: Recovery,
    /// A power loss during a save can damage files, because the drive uses FAT32 or exFAT.
    pub is_drive_fragile: bool,
}

pub struct OpenProject {
    pub folder: PathBuf,
    pub session: Arc<Session>,
    pub jobs: Arc<RoutingJobs>,
    pub simulations: Arc<SimulationJobs>,
    pub picked_models: PickedFiles,
    pub agents: AgentChannel,
    pub shown: Shown,
    deps: SessionDeps,
}

impl OpenProject {
    pub fn info(&self) -> ProjectInfo {
        ProjectInfo {
            folder: self.folder.to_string_lossy().into_owned(),
            recovery: self.session.recovery(),
            is_drive_fragile: self.deps.repository.is_drive_fragile(),
        }
    }

    /// With what the router has done by now, which ends its job.
    pub fn save_all(&self) -> Result<(), SessionError> {
        self.jobs.finish();
        self.session.save()
    }

    /// The project stays open, for agents as well, when its unsaved work cannot be discarded.
    fn close(&self, discard_unsaved: bool) -> Result<(), SessionError> {
        self.session.close(discard_unsaved)?;
        self.jobs.give_up();
        self.agents.stop();
        self.simulations.finish();
        Ok(())
    }
}

/// Holds at most one open project.
pub struct Projects {
    connect: Connect,
    router: Arc<dyn Router>,
    simulator: Arc<dyn Simulator>,
    events: Events,
    open: RwLock<Option<Arc<OpenProject>>>,
    /// Held during the whole of opening, closing and reloading, so that these never overlap.
    switching: Mutex<()>,
}

impl Projects {
    pub fn new(connect: Connect, router: Arc<dyn Router>, simulator: Arc<dyn Simulator>, events: Events) -> Self {
        Self { connect, router, simulator, events, open: RwLock::new(None), switching: Mutex::new(()) }
    }

    pub fn current(&self) -> Option<Arc<OpenProject>> {
        self.open.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn opened(&self) -> Result<Arc<OpenProject>, SessionError> {
        self.current().ok_or_else(no_project)
    }

    pub fn session(&self) -> Result<Arc<Session>, SessionError> {
        self.opened().map(|project| Arc::clone(&project.session))
    }

    /// Includes a change that is still being built.
    pub fn is_dirty(&self) -> bool {
        self.current().is_some_and(|project| project.session.has_unsaved_work())
    }

    /// The current project stays open when the new one cannot be opened.
    pub fn open(&self, folder: &Path, discard_unsaved: bool) -> Result<Arc<OpenProject>, SessionError> {
        let _turn = self.switching.lock().unwrap_or_else(PoisonError::into_inner);
        self.refuse_to_lose_work(discard_unsaved)?;
        if let Some(current) = self.current().filter(|current| is_same_folder(&current.folder, folder)) {
            return self.read_again(&current, discard_unsaved);
        }
        let project = self.start(folder, (self.connect)(folder)?)?;
        self.leave(discard_unsaved)?;
        self.show(Some(Arc::clone(&project)));
        Ok(project)
    }

    pub fn close(&self, discard_unsaved: bool) -> Result<(), SessionError> {
        let _turn = self.switching.lock().unwrap_or_else(PoisonError::into_inner);
        self.leave(discard_unsaved)
    }

    pub fn reload(&self, discard_unsaved: bool) -> Result<Arc<OpenProject>, SessionError> {
        let _turn = self.switching.lock().unwrap_or_else(PoisonError::into_inner);
        self.refuse_to_lose_work(discard_unsaved)?;
        let current = self.opened()?;
        self.read_again(&current, discard_unsaved)
    }

    /// Gives up unsaved work only for files that can be read. The folder stays locked meanwhile.
    fn read_again(&self, project: &OpenProject, discard_unsaved: bool) -> Result<Arc<OpenProject>, SessionError> {
        project.session.check_files()?;
        project.close(discard_unsaved)?;
        let reopened = self.start(&project.folder, project.deps.clone());
        self.show(reopened.as_ref().ok().cloned());
        reopened
    }

    fn leave(&self, discard_unsaved: bool) -> Result<(), SessionError> {
        self.refuse_to_lose_work(discard_unsaved)?;
        let Some(project) = self.current() else { return Ok(()) };
        project.close(discard_unsaved)?;
        self.show(None);
        let repository = Arc::downgrade(&project.deps.repository);
        drop(project);
        wait_until_released(&repository);
        Ok(())
    }

    fn start(&self, folder: &Path, deps: SessionDeps) -> Result<Arc<OpenProject>, SessionError> {
        let session = Arc::new(Session::open(deps.clone(), HostMode::App)?);
        let events = Arc::clone(&self.events);
        session.subscribe(Box::new(move |event| events(Event::Session(event))));
        let events = Arc::clone(&self.events);
        let progress = move |report: &_| events(Event::Routing(report));
        let jobs = Arc::new(RoutingJobs::new(Arc::clone(&session), Arc::clone(&self.router), progress));
        let events = Arc::clone(&self.events);
        let progress = move |report: &_| events(Event::Simulation(report));
        let simulations = SimulationJobs::new(Arc::clone(&session), Arc::clone(&self.simulator), progress);
        let simulations = Arc::new(simulations);
        let folder = folder.to_owned();
        let (picked_models, agents, shown) = Default::default();
        Ok(Arc::new(OpenProject { folder, session, jobs, simulations, picked_models, agents, shown, deps }))
    }

    fn show(&self, project: Option<Arc<OpenProject>>) {
        *self.open.write().unwrap_or_else(PoisonError::into_inner) = project;
    }

    pub fn refuse_to_lose_work(&self, discard_unsaved: bool) -> Result<(), SessionError> {
        if self.is_dirty() && !discard_unsaved {
            return Err(SessionError::new(ErrorCode::UnsavedWork, "the open project has unsaved changes"));
        }
        Ok(())
    }
}

fn no_project() -> SessionError {
    SessionError::new(ErrorCode::NotFound, "no project is open")
}

/// The same folder can be written in several ways, and its lock is already ours.
fn is_same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Queries that are still running keep the project folder locked for a moment.
fn wait_until_released(repository: &Weak<dyn ProjectRepository>) {
    let deadline = Instant::now() + RELEASE_WAIT;
    while repository.strong_count() > 0 {
        if Instant::now() > deadline {
            tracing::warn!("the closed project is still in use");
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub mod commands {
    use std::{path::PathBuf, sync::Arc};

    use allsmith_session::{ErrorCode, RecoveryAnswer, SessionError, Warning};
    use tauri::{AppHandle, Runtime, State};

    use super::ProjectInfo;
    use crate::{background, dialogs, state::Desktop};

    /// Asks where to put a new project and creates its folder. Returns nothing when cancelled.
    #[tauri::command]
    pub async fn project_create<R: Runtime>(
        app: AppHandle<R>,
        desktop: State<'_, Arc<Desktop>>,
        discard: bool,
    ) -> Result<Option<ProjectInfo>, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || match dialogs::pick_new_project_folder(&app)? {
            Some(folder) => desktop.create_project(&folder, discard).map(Some),
            None => Ok(None),
        })
        .await
    }

    /// Asks for an existing folder. Returns nothing when cancelled.
    #[tauri::command]
    pub async fn project_open_folder<R: Runtime>(
        app: AppHandle<R>,
        desktop: State<'_, Arc<Desktop>>,
        discard: bool,
    ) -> Result<Option<ProjectInfo>, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || match dialogs::pick_project_folder(&app)? {
            Some(folder) => desktop.open_project(&folder, discard).map(Some),
            None => Ok(None),
        })
        .await
    }

    /// Opens only folders that the user picked before.
    #[tauri::command]
    pub async fn project_open_recent(
        desktop: State<'_, Arc<Desktop>>,
        folder: String,
        discard: bool,
    ) -> Result<ProjectInfo, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || {
            if !desktop.settings.get().recent.contains(&folder) {
                return Err(SessionError::new(ErrorCode::InvalidArgs, "that project is not in the recent list"));
            }
            desktop.open_project(&PathBuf::from(folder), discard)
        })
        .await
    }

    /// Reads the project from disk again and drops unsaved changes.
    #[tauri::command]
    pub async fn project_reload(desktop: State<'_, Arc<Desktop>>) -> Result<ProjectInfo, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.reload_project(true)).await
    }

    #[tauri::command]
    pub async fn project_current(desktop: State<'_, Arc<Desktop>>) -> Result<Option<ProjectInfo>, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || Ok(desktop.projects.current().map(|project| project.info()))).await
    }

    #[tauri::command]
    pub async fn project_close(desktop: State<'_, Arc<Desktop>>, discard: bool) -> Result<(), SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.projects.close(discard)).await
    }

    /// While the router works, its job goes on and counts as unsaved. Whoever wants to leave stops it first.
    #[tauri::command]
    pub async fn project_save(desktop: State<'_, Arc<Desktop>>) -> Result<(), SessionError> {
        let session = desktop.projects.session()?;
        background::run(move || session.save()).await
    }

    #[tauri::command]
    pub async fn project_recover(
        desktop: State<'_, Arc<Desktop>>,
        answer: RecoveryAnswer,
    ) -> Result<Vec<Warning>, SessionError> {
        let session = desktop.projects.session()?;
        background::run(move || session.recover(answer)).await
    }
}
