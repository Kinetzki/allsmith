//! Connects the app to the real storage, geometry worker and agent channel.

use std::{error::Error, sync::Arc, time::Duration};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ModelRenderer, ToolDispatcher};
use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::Kernel;
use allsmith_part_library::{Library, PartLibrary, Places};
use allsmith_project_store::FolderRepository;
use allsmith_router_client::RouterProgram;
use allsmith_session::{SessionDeps, while_opening};
use allsmith_simulator_client::SimulatorProgram;
use tauri::{App, Manager, Runtime};

use crate::{
    agent_access::{self, AgentKit, AppHost, AppWindow},
    app_log::AppLog,
    events::Events,
    project::{Connect, OpenProject},
    settings::SettingsFile,
    state::Desktop,
};

const SETTINGS_FILE: &str = "settings.json";
/// A window that has not answered an agent by then hangs, or is still being built.
const PATIENCE: Duration = Duration::from_secs(5);

pub fn desktop<R: Runtime>(app: &App<R>, events: Events) -> Result<Arc<Desktop>, Box<dyn Error>> {
    let log = AppLog::open(&app.path().app_log_dir()?);
    let log = log.inspect_err(|cause| eprintln!("this run has no log file: {cause}")).ok().map(Arc::new);
    if let Some(log) = &log {
        log.start();
    }
    let settings = SettingsFile::load(app.path().app_config_dir()?.join(SETTINGS_FILE));
    let kernel = Arc::new(KernelClient::beside_current_exe()?);
    let library = Arc::new(PartLibrary::new(Places::beside_current_exe(&settings.get().folders)?));
    let router = Arc::new(RouterProgram::beside_current_exe()?);
    let simulator = Arc::new(SimulatorProgram::beside_current_exe()?);
    let connect = connect(kernel, library.clone());
    let take_picture = agent_access::of_window(app.handle().clone());
    let window = Arc::new(AppWindow::new(Arc::clone(&events), take_picture, PATIENCE));
    app.manage(Arc::clone(&window));
    Ok(Desktop::new(connect, library, router, simulator, for_agents(log, window), settings, events))
}

/// One geometry worker and one library serve every project that is opened during a run.
pub fn connect(kernel: Arc<dyn Kernel>, library: Arc<dyn Library>) -> Connect {
    Box::new(move |folder| {
        let repository = FolderRepository::open(folder).map_err(while_opening)?;
        Ok(SessionDeps { kernel: Arc::clone(&kernel), repository: Arc::new(repository), library: Arc::clone(&library) })
    })
}

/// What agents can do in an open project. They all share one graphics device.
pub fn for_agents(log: Option<Arc<AppLog>>, window: Arc<AppWindow>) -> AgentKit {
    let renderer: Arc<dyn ModelRenderer> = Arc::new(LazyRenderer::default());
    let shown = Arc::clone(&window);
    let make_tools = Box::new(move |project: &OpenProject| -> Arc<dyn ToolDispatcher> {
        let (session, jobs) = (Arc::clone(&project.session), Arc::clone(&project.jobs));
        let host = AppHost { folder: project.folder.clone(), log: log.clone(), window: Arc::clone(&shown) };
        let tools = AgentTools::new(session, jobs, Arc::clone(&project.simulations), Arc::clone(&renderer));
        Arc::new(tools.with_host(Arc::new(host)))
    });
    AgentKit { make_tools, window }
}
