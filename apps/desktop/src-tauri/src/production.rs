//! Connects the app to the real storage, geometry worker and agent channel.

use std::{error::Error, fs::File, path::Path, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ModelRenderer};
use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::Kernel;
use allsmith_part_library::{Library, PartLibrary, Places};
use allsmith_project_store::FolderRepository;
use allsmith_router_client::RouterProgram;
use allsmith_session::{SessionDeps, while_opening};
use allsmith_simulator_client::SimulatorProgram;
use tauri::{App, Manager, Runtime};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{Layer, filter::Targets, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{agent_access::MakeTools, events::Events, project::Connect, settings::SettingsFile, state::Desktop};

const SETTINGS_FILE: &str = "settings.json";
const LOG_FILE: &str = "allsmith.log";

pub fn desktop<R: Runtime>(app: &App<R>, events: Events) -> Result<Desktop, Box<dyn Error>> {
    if let Err(cause) = log_to(&app.path().app_log_dir()?) {
        eprintln!("this run has no log file: {cause}");
    }
    let settings = SettingsFile::load(app.path().app_config_dir()?.join(SETTINGS_FILE));
    let kernel = Arc::new(KernelClient::beside_current_exe()?);
    let library = Arc::new(PartLibrary::new(Places::beside_current_exe(&settings.get().folders)?));
    let router = Arc::new(RouterProgram::beside_current_exe()?);
    let simulator = Arc::new(SimulatorProgram::beside_current_exe()?);
    let connect = connect(kernel, library.clone());
    Ok(Desktop::new(connect, library, router, simulator, agent_tools(), settings, events))
}

/// One geometry worker and one library serve every project that is opened during a run.
pub fn connect(kernel: Arc<dyn Kernel>, library: Arc<dyn Library>) -> Connect {
    Box::new(move |folder| {
        let repository = FolderRepository::open(folder).map_err(while_opening)?;
        Ok(SessionDeps { kernel: Arc::clone(&kernel), repository: Arc::new(repository), library: Arc::clone(&library) })
    })
}

/// What agents can do in an open project. They all share one graphics device.
pub fn agent_tools() -> MakeTools {
    let renderer: Arc<dyn ModelRenderer> = Arc::new(LazyRenderer::default());
    Box::new(move |project| {
        let (session, jobs) = (Arc::clone(&project.session), Arc::clone(&project.jobs));
        Arc::new(AgentTools::new(session, jobs, Arc::clone(&project.simulations), Arc::clone(&renderer)))
    })
}

/// Replaces the previous run's log.
fn log_to(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let file = File::create(folder.join(LOG_FILE))?;
    // The protocol library logs whole messages below warnings, and those hold the user's designs.
    let filter = Targets::new().with_default(LevelFilter::INFO).with_target("rmcp", LevelFilter::WARN);
    let to_file = fmt::layer().with_ansi(false).with_writer(Arc::new(file)).with_filter(filter);
    if let Err(cause) = tracing_subscriber::registry().with(to_file).try_init() {
        eprintln!("logging was already set up: {cause}");
    }
    Ok(())
}
