use std::{
    collections::BTreeMap,
    fmt::Debug,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use allsmith_desktop_lib::{
    agent_access::AppWindow,
    app,
    app_log::AppLog,
    production,
    project::Connect,
    settings::{Settings, SettingsFile},
    state::Desktop,
    window::{Answer, Ask, MAIN, StandIn},
};
use allsmith_electronics_model::testing::Sample;
use allsmith_flat_scene::{Mark, SceneUpdate};
use allsmith_router_client::{RouterError, testing::FakeRouter};
use allsmith_session::{
    Session, SessionDeps,
    testing::{
        FakeKernel, MemoryLibrary, MemoryRepository,
        samples::{BoxPart, box_part},
    },
};
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};
use tauri::{
    App, Listener, Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, noop_assets},
    webview::InvokeRequest,
};
use tempfile::TempDir;

const HOME: &str = "http://tauri.localhost";
/// How long agents wait for the window. Long enough for a test that answers.
pub const PATIENCE: Duration = Duration::from_millis(1_000);
pub const PICTURE: &str = "UElD";

/// The app with its main window, and a place for its settings and project folders.
pub struct Window {
    pub app: App<MockRuntime>,
    pub page: WebviewWindow<MockRuntime>,
    pub disk: TempDir,
}

/// A window on a project in memory, made of one box.
pub struct Rig {
    pub window: Window,
    pub sample: BoxPart,
    pub folder: String,
    pub repository: Arc<MemoryRepository>,
}

/// Starts the app with the settings that lie on this disk. `ask` answers for the user when the app asks about unsaved
/// work itself.
pub fn build(
    disk: &TempDir,
    connect: Connect,
    router: FakeRouter,
    simulator: FakeSimulator,
    ask: Ask<MockRuntime>,
) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let file = settings_file(disk);
    let mut context = tauri::generate_context!(assets = noop_assets(), test = true);
    // The window is made here instead, because its data belongs into the test's own folder.
    context.config_mut().app.windows.clear();
    let log = Arc::new(AppLog::open(&disk.path().join("logs")).unwrap());
    let builder = mock_builder().manage(StandIn::new(ask)).manage(Arc::clone(&log));
    let app = app::build(builder, context, |app, events| {
        let library = Arc::new(MemoryLibrary::default());
        let agents_window = AppWindow::new(Arc::clone(&events), Box::new(|_| Ok(PICTURE.to_owned())), PATIENCE);
        let agents_window = Arc::new(agents_window);
        app.manage(Arc::clone(&agents_window));
        let (tools, settings) = (production::for_agents(Some(log), agents_window), SettingsFile::load(file));
        Ok(Desktop::new(connect, library, Arc::new(router), Arc::new(simulator), tools, settings, events))
    })
    .unwrap();
    let page = WebviewWindowBuilder::new(&app, MAIN, Default::default()).data_directory(disk.path().join("web"));
    let page = page.build().unwrap();
    (app, page)
}

/// For whoever routes nothing.
pub fn no_router() -> FakeRouter {
    FakeRouter::new(|_, _| Err(RouterError::Stopped))
}

pub fn settings_file(disk: &TempDir) -> PathBuf {
    disk.path().join("settings.json")
}

/// Real project folders with the stand-in for the geometry kernel.
pub fn on_disk() -> Connect {
    on_disk_with(Arc::new(FakeKernel::new()))
}

pub fn on_disk_with(kernel: Arc<FakeKernel>) -> Connect {
    production::connect(kernel, Arc::new(MemoryLibrary::default()))
}

impl Window {
    pub fn new(connect: impl FnOnce(&Path) -> (Connect, Vec<PathBuf>), agent_access: bool) -> Self {
        Self::routed_by(no_router(), connect, agent_access)
    }

    pub fn routed_by(
        router: FakeRouter,
        connect: impl FnOnce(&Path) -> (Connect, Vec<PathBuf>),
        agent_access: bool,
    ) -> Self {
        Self::with_programs(router, FakeSimulator::endless(), connect, agent_access)
    }

    pub fn with_programs(
        router: FakeRouter,
        simulator: FakeSimulator,
        connect: impl FnOnce(&Path) -> (Connect, Vec<PathBuf>),
        agent_access: bool,
    ) -> Self {
        let disk = TempDir::new().unwrap();
        let (connect, recent) = connect(disk.path());
        let recent = recent.iter().map(|folder| folder.display().to_string()).collect();
        let settings = Settings { agent_access, recent, ..Settings::default() };
        std::fs::write(settings_file(&disk), serde_json::to_vec(&settings).unwrap()).unwrap();
        Self::on(disk, connect, router, simulator)
    }

    pub fn on(disk: TempDir, connect: Connect, router: FakeRouter, simulator: FakeSimulator) -> Self {
        let (app, page) = build(&disk, connect, router, simulator, Box::new(|_, _| Answer::Cancel));
        Self { app, page, disk }
    }

    pub fn desktop(&self) -> Arc<Desktop> {
        Arc::clone(&self.app.state::<Arc<Desktop>>())
    }

    pub fn session(&self) -> Arc<Session> {
        self.desktop().projects.session().unwrap()
    }

    pub fn answer_from(&self, page: &str, command: &str, arguments: Value) -> Result<InvokeResponseBody, Value> {
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: page.parse().unwrap(),
            body: InvokeBody::Json(arguments),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        get_ipc_response(&self.page, request)
    }

    pub fn answer(&self, command: &str, arguments: Value) -> Result<InvokeResponseBody, Value> {
        self.answer_from(HOME, command, arguments)
    }

    pub fn call(&self, command: &str, arguments: Value) -> Value {
        self.answer(command, arguments).unwrap_or_else(|error| panic!("{command}: {error}")).deserialize().unwrap()
    }

    pub fn refusal(&self, command: &str, arguments: Value) -> Value {
        refused(command, self.answer(command, arguments))
    }

    pub fn open(&self, folder: &Path) -> Value {
        self.call("project_open_recent", json!({ "folder": folder, "discard": false }))
    }

    /// Everything the web view hears from now on.
    pub fn heard(&self, event: &str) -> Arc<Mutex<Vec<Value>>> {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&heard);
        self.page.listen_any(event, move |event| {
            log.lock().unwrap().push(serde_json::from_str(event.payload()).unwrap());
        });
        heard
    }
}

impl Rig {
    pub fn new() -> Self {
        Self::with_access(false)
    }

    pub fn with_access(agent_access: bool) -> Self {
        let rig = Self::closed(agent_access);
        rig.window.open(Path::new(&rig.folder));
        let commands = serde_json::to_value(&rig.sample.commands).unwrap();
        rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
        rig.window.call("project_save", json!({}));
        rig
    }

    /// The project is in the recent list, but not open yet.
    pub fn closed(agent_access: bool) -> Self {
        let repository = Arc::new(MemoryRepository::new());
        let (kernel, library) = (Arc::new(FakeKernel::new()), Arc::new(library()));
        let deps = SessionDeps { kernel, repository: repository.clone(), library };
        let connect: Connect = Box::new(move |_| Ok(deps.clone()));
        let mut folder = PathBuf::new();
        let window = Window::new(
            |disk| {
                folder = disk.join("Bracket");
                std::fs::create_dir(&folder).unwrap();
                (connect, vec![folder.clone()])
            },
            agent_access,
        );
        let sample = box_part("Base", [30.0, 20.0, 10.0]);
        Self { window, sample, folder: folder.display().to_string(), repository }
    }

    pub fn rename(&self, name: &str) -> Value {
        json!({ "commands": [{ "type": "rename_part", "part": self.sample.part, "name": name }], "label": null })
    }

    pub fn snapshot(&self) -> Value {
        self.window.call("query_snapshot", json!({ "known": null }))["snapshot"].take()
    }

    /// With the pieces that the web view does not have.
    pub fn flat_scene(&self, request: &Value, known: &BTreeMap<String, Mark>) -> SceneUpdate {
        let answer = self.window.answer("flat_scene_changes", json!({ "request": request, "known": known })).unwrap();
        let InvokeResponseBody::Raw(bytes) = answer else { panic!("scenes must not travel as JSON") };
        SceneUpdate::decode(&bytes).unwrap()
    }
}

/// With the parts of the sample circuit.
fn library() -> MemoryLibrary {
    let Sample { symbols, footprints, .. } = Sample::new();
    let symbols = symbols.into_iter().map(Arc::unwrap_or_clone);
    MemoryLibrary::new(symbols, footprints.into_iter().map(Arc::unwrap_or_clone))
}

/// The project as a crash would leave it on disk. The running app keeps its lock on the original.
pub fn after_a_crash(folder: &Path) -> TempDir {
    let copy = TempDir::new().unwrap();
    copy_files(folder, copy.path());
    copy
}

fn copy_files(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            std::fs::create_dir(&target).unwrap();
            copy_files(&entry.path(), &target);
        } else if entry.file_name() != "lock" {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn refused<T: Debug>(command: &str, answer: Result<T, Value>) -> Value {
    match answer {
        Err(error) => error,
        Ok(answer) => panic!("{command} was not refused: {answer:?}"),
    }
}
