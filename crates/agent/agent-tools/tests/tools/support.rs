use std::sync::{Arc, Mutex};

use allsmith_agent_tools::{AgentTools, ModelRenderer, ToolDispatcher, ToolError, ToolOutput};
use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{RenderError, ViewSpec};
use allsmith_session::{
    HostMode, Session, SessionDeps, Snapshot,
    testing::{FakeKernel, MemoryRepository},
};
use serde_json::{Value, json};

pub const FAKE_PNG: &[u8] = b"\x89PNG fake";

pub struct Drawn {
    pub scene: Vec<SceneBody>,
    pub view: ViewSpec,
    pub size: (u32, u32),
}

/// Remembers what it was asked to draw.
#[derive(Default)]
pub struct RecordingRenderer {
    pub drawn: Mutex<Vec<Drawn>>,
    pub failure: Mutex<Option<RenderError>>,
}

impl ModelRenderer for RecordingRenderer {
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        if let Some(failure) = self.failure.lock().unwrap().clone() {
            return Err(failure);
        }
        self.drawn.lock().unwrap().push(Drawn { scene: scene.to_vec(), view: *view, size: (width, height) });
        Ok(FAKE_PNG.to_vec())
    }
}

pub struct Bench {
    pub tools: AgentTools,
    pub session: Arc<Session>,
    pub repository: Arc<MemoryRepository>,
    pub renderer: Arc<RecordingRenderer>,
}

impl Bench {
    pub fn new() -> Self {
        Self::hosted_by(HostMode::App)
    }

    pub fn hosted_by(host: HostMode) -> Self {
        let repository = Arc::new(MemoryRepository::new());
        let deps = SessionDeps { kernel: Arc::new(FakeKernel::new()), repository: repository.clone() };
        let session = Arc::new(Session::open(deps, host).unwrap());
        let renderer = Arc::new(RecordingRenderer::default());
        let tools = AgentTools::new(session.clone(), renderer.clone());
        Self { tools, session, repository, renderer }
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
