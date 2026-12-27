//! The same questions to one app, through `cad-mcp` and through its port.

use std::{path::Path, sync::Arc};

use allsmith_agent_port::{AgentPort, Key, Limits};
use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolDispatcher};
use allsmith_attach_channel::AttachServer;
use allsmith_mcp_handler::McpHandler;
use allsmith_mcp_test_client::{Client, PortClient, hello};
use allsmith_router_client::{RouterError, testing::FakeRouter};
use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::{
    HostMode, Session, SessionDeps,
    testing::{FakeKernel, MemoryLibrary, MemoryRepository},
};
use allsmith_simulation_jobs::SimulationJobs;
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::SERVER;

struct App {
    pipe: Client,
    port: PortClient,
    _open: (AttachServer, AgentPort, TempDir),
}

impl App {
    fn new() -> Self {
        let (kernel, repository) = (Arc::new(FakeKernel::new()), Arc::new(MemoryRepository::new()));
        let deps = SessionDeps { kernel, repository, library: Arc::new(MemoryLibrary::default()) };
        let session = Arc::new(Session::open(deps, HostMode::App).unwrap());
        let router = Arc::new(FakeRouter::new(|_, _| Err(RouterError::Stopped)));
        let jobs = Arc::new(RoutingJobs::new(Arc::clone(&session), router, |_| {}));
        let simulator = Arc::new(FakeSimulator::at_rest(&[]));
        let simulations = Arc::new(SimulationJobs::new(Arc::clone(&session), simulator, |_| {}));
        let tools: Arc<dyn ToolDispatcher> =
            Arc::new(AgentTools::new(session, jobs, simulations, Arc::new(LazyRenderer::default())));

        let folder = tempfile::tempdir().unwrap();
        let attached = AttachServer::start(folder.path(), Arc::clone(&tools)).unwrap();
        let key = Key::random().unwrap();
        let authorization = format!("Bearer {}", key.as_str());
        let port = AgentPort::open(0, key, Limits::default(), McpHandler::new(tools)).unwrap();
        Self {
            pipe: Client::without_handshake(Path::new(SERVER), folder.path()),
            port: PortClient::new(&port.url(), &authorization),
            _open: (attached, port, folder),
        }
    }

    /// What both ways answer, without the number of the question.
    fn ask(&mut self, method: &str, params: &Value) -> Value {
        let [pipe, port] =
            [self.pipe.request(method, params.clone()), self.port.request(method, params.clone())].map(|mut answer| {
                answer["id"].take();
                answer
            });
        assert_eq!(pipe, port, "{method} {params}");
        port
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.ask("tools/call", &json!({ "name": tool, "arguments": arguments }))
    }
}

#[test]
fn t_seam_50_both_ways_offer_the_same() {
    let mut app = App::new();
    let welcome = app.ask("initialize", &hello());
    assert_eq!(welcome["result"]["serverInfo"]["name"], "allsmith");
    assert!(welcome["result"]["instructions"].as_str().unwrap().contains("base_revision"), "{welcome}");
    let offered = app.ask("tools/list", &json!({}));
    let tools = offered["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "route_board"), "{offered}");
}

#[test]
fn t_seam_50_both_ways_give_the_same_results_and_errors() {
    let mut app = App::new();
    app.pipe.request("initialize", hello());
    app.call("project_info", json!({}));
    let revision = app.port.call("project_info", json!({})).unwrap()["revision"].clone();

    let plate = json!({ "base_revision": revision, "name": "Plate" });
    let added = app.port.call("add_part", plate.clone()).unwrap();
    let revision = added["revision"].clone();
    let cover = app.pipe.call("add_part", json!({ "base_revision": revision, "name": "Cover" })).unwrap();
    assert_ne!(cover["revision"], revision);

    let model = app.call("get_model", json!({ "item": { "type": "part", "id": added["part"] } }));
    assert!(model.to_string().contains("Plate"), "{model}");

    let code = |answer: &Value| answer["result"]["structuredContent"]["code"].as_str().unwrap().to_owned();
    assert_eq!(code(&app.call("add_part", plate)), "STALE_REVISION");
    assert_eq!(code(&app.call("add_part", json!({ "name": "No revision" }))), "INVALID_ARGS");
    let unknown = app.call("save", json!({}));
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");
}
