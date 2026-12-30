use std::{
    io,
    path::Path,
    sync::{Arc, Mutex},
};

use allsmith_agent_tools::{
    AgentTools, Host, ModelRenderer, Program, Run, ToShow, ToolDispatcher, ToolError, ToolOutput, Window, WindowError,
    WindowState,
};
use allsmith_electronics_model::{
    Footprint, LibraryRef,
    testing::{
        chip, controller,
        simulating::{diode, regulator},
        supply, two_pins,
    },
};
use allsmith_flat_scene::FlatScene;
use allsmith_kicad_format::testing::BLINKER;
use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{RenderError, Section, ViewSpec};
use allsmith_router_client::{RouterError, testing::FakeRouter};
use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::{
    HostMode, Session, SessionDeps, Snapshot,
    testing::{FakeKernel, MemoryLibrary, MemoryRepository},
};
use allsmith_simulation_jobs::SimulationJobs;
use allsmith_simulator_client::{Simulator, testing::FakeSimulator};
use serde_json::{Value, json};

pub const FAKE_PNG: &[u8] = b"\x89PNG fake";

pub struct Drawn {
    pub scene: Vec<SceneBody>,
    pub view: ViewSpec,
    pub section: Option<Section>,
    pub size: (u32, u32),
}

/// Remembers what it was asked to draw.
#[derive(Default)]
pub struct RecordingRenderer {
    pub drawn: Mutex<Vec<Drawn>>,
    pub sheets: Mutex<Vec<(FlatScene, (u32, u32))>>,
    pub failure: Mutex<Option<RenderError>>,
}

impl ModelRenderer for RecordingRenderer {
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        section: Option<Section>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        if let Some(failure) = self.failure.lock().unwrap().clone() {
            return Err(failure);
        }
        let drawn = Drawn { scene: scene.to_vec(), view: *view, section, size: (width, height) };
        self.drawn.lock().unwrap().push(drawn);
        Ok(FAKE_PNG.to_vec())
    }

    fn render_flat_png(&self, scene: &FlatScene, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
        if let Some(failure) = self.failure.lock().unwrap().clone() {
            return Err(failure);
        }
        self.sheets.lock().unwrap().push((scene.clone(), (width, height)));
        Ok(FAKE_PNG.to_vec())
    }
}

/// Remembers what it was shown, unless it has something against it.
#[derive(Default)]
pub struct PlayedWindow {
    pub state: Mutex<WindowState>,
    pub shown: Mutex<Vec<ToShow>>,
    pub refusal: Mutex<Option<WindowError>>,
}

impl PlayedWindow {
    pub const PICTURE: &str = "UElD";

    fn admit(&self) -> Result<(), WindowError> {
        self.refusal.lock().unwrap().clone().map_or(Ok(()), Err)
    }
}

impl Window for PlayedWindow {
    fn state(&self) -> Result<WindowState, WindowError> {
        self.admit().map(|()| self.state.lock().unwrap().clone())
    }

    fn show(&self, wanted: ToShow) -> Result<(), WindowError> {
        self.admit().map(|()| self.shown.lock().unwrap().push(wanted))
    }

    fn picture(&self) -> Result<String, WindowError> {
        self.admit().map(|()| Self::PICTURE.to_owned())
    }
}

/// The program around the project, as the tests want it to be.
pub struct PlayedHost {
    pub program: Program,
    /// Of this run and the one before.
    pub logs: Mutex<[Option<String>; 2]>,
    pub is_log_locked: Mutex<bool>,
    /// Only the app has it.
    pub window: PlayedWindow,
}

impl PlayedHost {
    pub const FOLDER: &str = r"C:\Users\Jo Doe\Plate";

    fn new(mode: HostMode) -> Self {
        let program = if mode == HostMode::App { Program::App } else { Program::Server };
        let (logs, is_log_locked) = Default::default();
        Self { program, logs, is_log_locked, window: PlayedWindow::default() }
    }
}

impl Host for PlayedHost {
    fn program(&self) -> Program {
        self.program
    }

    fn folder(&self) -> &Path {
        Path::new(Self::FOLDER)
    }

    fn log(&self, run: Run) -> io::Result<Option<String>> {
        if *self.is_log_locked.lock().unwrap() {
            return Err(io::Error::other(r"C:\Users\Jo Doe\log.txt is locked"));
        }
        let [current, previous] = &*self.logs.lock().unwrap();
        Ok(if run == Run::Current { current.clone() } else { previous.clone() })
    }

    fn window(&self) -> Option<&dyn Window> {
        (self.program == Program::App).then_some(&self.window as &dyn Window)
    }
}

pub struct Bench {
    pub tools: AgentTools,
    pub session: Arc<Session>,
    pub jobs: Arc<RoutingJobs>,
    pub simulations: Arc<SimulationJobs>,
    pub repository: Arc<MemoryRepository>,
    pub library: Arc<MemoryLibrary>,
    pub renderer: Arc<RecordingRenderer>,
    pub host: Arc<PlayedHost>,
}

impl Bench {
    pub fn new() -> Self {
        Self::hosted_by(HostMode::App)
    }

    pub fn hosted_by(host: HostMode) -> Self {
        Self::with(host, no_router(), FakeSimulator::at_rest(&[]))
    }

    pub fn routed_by(router: FakeRouter) -> Self {
        Self::with(HostMode::App, router, FakeSimulator::at_rest(&[]))
    }

    pub fn simulated_by(simulator: impl Simulator + 'static) -> Self {
        Self::with(HostMode::App, no_router(), simulator)
    }

    pub fn with(host: HostMode, router: FakeRouter, simulator: impl Simulator + 'static) -> Self {
        Self::on(Arc::new(MemoryRepository::new()), host, router, simulator)
    }

    /// On a project that is there already.
    pub fn on(
        repository: Arc<MemoryRepository>,
        host: HostMode,
        router: FakeRouter,
        simulator: impl Simulator + 'static,
    ) -> Self {
        let (kernel, library) = (Arc::new(FakeKernel::new()), Arc::new(library()));
        let deps = SessionDeps { kernel, repository: repository.clone(), library: library.clone() };
        let session = Arc::new(Session::open(deps, host).unwrap());
        let renderer = Arc::new(RecordingRenderer::default());
        let jobs = Arc::new(RoutingJobs::new(session.clone(), Arc::new(router), |_| {}));
        let simulations = Arc::new(SimulationJobs::new(session.clone(), Arc::new(simulator), |_| {}));
        let host = Arc::new(PlayedHost::new(host));
        let tools = AgentTools::new(session.clone(), jobs.clone(), simulations.clone(), renderer.clone());
        Self { tools: tools.with_host(host.clone()), session, jobs, simulations, repository, library, renderer, host }
    }

    /// The sample of KiCad's formats, in a folder of the project.
    pub fn add_kicad_project(&self) {
        for (path, text) in BLINKER {
            self.repository.add_external(format!("vendor/blinker/{path}"), text);
        }
    }

    pub fn call(&self, tool: &str, arguments: Value) -> Result<Value, ToolError> {
        match self.tools.dispatch(tool, arguments)? {
            ToolOutput::Json { value } => Ok(value),
            ToolOutput::Image { .. } => panic!("{tool} returned a picture"),
        }
    }

    /// A change on top of the current revision that has to work.
    pub fn change(&self, tool: &str, mut arguments: Value) -> Value {
        arguments["base_revision"] = json!(self.revision());
        self.call(tool, arguments).unwrap_or_else(|error| panic!("{tool}: {error}"))
    }

    /// A change on top of the current revision that has to be refused.
    pub fn refused(&self, tool: &str, mut arguments: Value) -> ToolError {
        arguments["base_revision"] = json!(self.revision());
        let before = self.state();
        let error = self.call(tool, arguments).unwrap_err();
        assert_eq!(self.state(), before, "{tool} changed something although it failed");
        error
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.session.snapshot()
    }

    pub fn revision(&self) -> u64 {
        self.snapshot().revision
    }

    /// Everything a refused call has to leave alone.
    pub fn state(&self) -> Value {
        json!(*self.snapshot())
    }

    /// A box from the origin to `size` with the ids of its part, sketch and extrusion.
    pub fn add_box(&self, name: &str, size: [f64; 3]) -> BoxIds {
        let part = self.change("add_part", json!({ "name": name }))["part"].clone();
        let drawn = self.change(
            "add_sketch",
            json!({
                "part": part,
                "plane": { "type": "xy" },
                "shapes": [{ "type": "rectangle", "label": "base", "min": [0, 0], "max": [size[0], size[1]] }],
            }),
        );
        let sketch = drawn["sketch"].clone();
        let kind = json!({ "type": "extrude", "sketch": sketch, "distance": size[2] });
        let extrude = self.change("add_feature", json!({ "part": part, "kind": kind }))["feature"].clone();
        BoxIds { part, sketch, extrude, labels: drawn["ids"].clone() }
    }

    /// Faces and edges of `part` that fit the filters.
    pub fn shapes(&self, part: &Value, mut filters: Value) -> Vec<Value> {
        filters["part"] = part.clone();
        self.call("get_topology", filters).unwrap()["shapes"].as_array().unwrap().clone()
    }

    pub fn face(&self, part: &Value, direction: [i32; 3]) -> Value {
        let found = self.shapes(part, json!({ "kind": "face", "direction": direction }));
        assert_eq!(found.len(), 1);
        found[0]["reference"].clone()
    }

    pub fn volume(&self, part: &Value) -> f64 {
        self.call("get_topology", json!({ "part": part })).unwrap()["bodies"][0]["volume"].as_f64().unwrap()
    }
}

pub fn no_router() -> FakeRouter {
    FakeRouter::new(|_, _| Err(RouterError::Stopped))
}

/// Offers `Device:R`, `Device:C`, `Device:D`, `Device:MCU`, `Device:AMS1117-3.3`, the supply symbol `Device:GND` and a
/// footprint for the resistor.
fn library() -> MemoryLibrary {
    let name = "R_0603_1608Metric";
    let resistor = Footprint { source: Some(LibraryRef::new("Resistor_SMD", name)), ..chip(name) };
    let symbols = [two_pins("R", "R"), two_pins("C", "C"), diode(), controller(), regulator(), supply("GND")];
    MemoryLibrary::new(symbols, [resistor])
}

pub struct BoxIds {
    pub part: Value,
    pub sketch: Value,
    pub extrude: Value,
    /// Label to id, for everything in the sketch.
    pub labels: Value,
}

pub fn part_ref(part: &Value) -> Value {
    json!({ "type": "part", "id": part })
}
