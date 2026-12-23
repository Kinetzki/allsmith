use std::{
    fmt::Debug,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use allsmith_desktop_lib::{
    app, production,
    project::Connect,
    settings::{Settings, SettingsFile},
    state::Desktop,
    window::{Answer, Ask, MAIN, StandIn},
};
use allsmith_session::{
    Session, SessionDeps,
    testing::{
        FakeKernel, MemoryRepository,
        samples::{BoxPart, box_part},
    },
};
use serde_json::{Value, json};
use tauri::{
    App, Listener, Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, noop_assets},
    webview::InvokeRequest,
};
use tempfile::TempDir;

const HOME: &str = "http://tauri.localhost";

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

/// Starts the app. `recent` are the folders the user opened before, `ask` answers for the user when
/// the app asks about unsaved work itself.
pub fn build(
    disk: &TempDir,
    connect: Connect,
    agent_access: bool,
    recent: &[&Path],
    ask: Ask<MockRuntime>,
) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let recent = recent.iter().map(|folder| folder.display().to_string()).collect();
    let settings = Settings { agent_access, recent, ..Settings::default() };
    let file = settings_file(disk);
    std::fs::write(&file, serde_json::to_vec(&settings).unwrap()).unwrap();
    let mut context = tauri::generate_context!(assets = noop_assets(), test = true);
    // The window is made here instead, because its data belongs into the test's own folder.
    context.config_mut().app.windows.clear();
    let app = app::build(mock_builder().manage(StandIn::new(ask)), context, |_, events| {
        Ok(Desktop::new(connect, production::listen(), SettingsFile::load(file), events))
    })
    .unwrap();
    let page = WebviewWindowBuilder::new(&app, MAIN, Default::default()).data_directory(disk.path().join("web"));
    let page = page.build().unwrap();
    (app, page)
}

pub fn settings_file(disk: &TempDir) -> PathBuf {
    disk.path().join("settings.json")
}

/// Real project folders with the stand-in for the geometry kernel.
pub fn on_disk() -> Connect {
    production::connect(Arc::new(FakeKernel::new()))
}

impl Window {
    pub fn new(connect: impl FnOnce(&Path) -> (Connect, Vec<PathBuf>), agent_access: bool) -> Self {
        let disk = TempDir::new().unwrap();
        let (connect, recent) = connect(disk.path());
        let recent: Vec<_> = recent.iter().map(PathBuf::as_path).collect();
        let (app, page) = build(&disk, connect, agent_access, &recent, Box::new(|_, _| Answer::Cancel));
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
        let deps = SessionDeps { kernel: Arc::new(FakeKernel::new()), repository: repository.clone() };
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
        self.window.call("query_snapshot", json!({}))
    }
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
