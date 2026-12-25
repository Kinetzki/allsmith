//! Connects the app to the real storage, geometry worker and agent channel.

use std::{error::Error, fs::File, path::Path, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ModelRenderer};
use allsmith_attach_channel::AttachServer;
use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::Kernel;
use allsmith_part_library::{Library, PartLibrary, Places};
use allsmith_project_store::FolderRepository;
use allsmith_router_client::RouterProgram;
use allsmith_session::{SessionDeps, while_opening};
use tauri::{App, Manager, Runtime};

use crate::{agent_access::Listen, events::Events, project::Connect, settings::SettingsFile, state::Desktop};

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
    Ok(Desktop::new(connect(kernel, library.clone()), library, router, listen(), settings, events))
}

/// One geometry worker and one library serve every project that is opened during a run.
pub fn connect(kernel: Arc<dyn Kernel>, library: Arc<dyn Library>) -> Connect {
    Box::new(move |folder| {
        let repository = FolderRepository::open(folder).map_err(while_opening)?;
        Ok(SessionDeps { kernel: Arc::clone(&kernel), repository: Arc::new(repository), library: Arc::clone(&library) })
    })
}

/// Lets agents use the open project over a named pipe. They all share one graphics device.
pub fn listen() -> Listen {
    let renderer: Arc<dyn ModelRenderer> = Arc::new(LazyRenderer::default());
    Box::new(move |project| {
        let (session, jobs) = (Arc::clone(&project.session), Arc::clone(&project.jobs));
        let tools = AgentTools::new(session, jobs, Arc::clone(&renderer));
        match AttachServer::start(&project.folder, Arc::new(tools)) {
            Ok(server) => Ok(Box::new(server)),
            Err(cause) => {
                tracing::error!(?cause, "the agent channel could not be opened");
                Err("The connection for agents could not be opened.".to_owned())
            }
        }
    })
}

/// Replaces the previous run's log.
fn log_to(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let file = File::create(folder.join(LOG_FILE))?;
    let installed = tracing_subscriber::fmt().with_ansi(false).with_writer(Arc::new(file)).try_init();
    if let Err(cause) = installed {
        eprintln!("logging was already set up: {cause}");
    }
    Ok(())
}
