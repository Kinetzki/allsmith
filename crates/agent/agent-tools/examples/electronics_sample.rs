//! Writes the circuit and board of the window's demo, made with the shipped library the way an agent would.
//!
//! `cargo run -p allsmith-agent-tools --example electronics_sample` needs `scripts/fetch-libraries.ps1` first.

use std::{collections::BTreeMap, error::Error, fs, path::Path, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolDispatcher, ToolOutput};
use allsmith_part_library::{KicadShapes, PartLibrary, Places};
use allsmith_router_client::{RouterError, testing::FakeRouter};
use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::{
    HostMode, SceneRequest, Session, SessionDeps,
    testing::{FakeKernel, MemoryRepository},
};
use allsmith_simulation_jobs::SimulationJobs;
use allsmith_simulator_client::testing::FakeSimulator;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
const SAMPLE: &str = "apps/desktop/src/generated/samples/electronics.json";

type Outcome<T> = Result<T, Box<dyn Error>>;

struct Agent {
    session: Arc<Session>,
    tools: AgentTools,
}

impl Agent {
    fn call(&self, tool: &str, arguments: Value) -> Outcome<Value> {
        match self.tools.dispatch(tool, arguments)? {
            ToolOutput::Json { value } => Ok(value),
            ToolOutput::Image { .. } => Err(format!("{tool} returned a picture").into()),
        }
    }

    fn change(&self, tool: &str, mut arguments: Value) -> Outcome<Value> {
        arguments["base_revision"] = json!(self.session.snapshot().revision);
        self.call(tool, arguments)
    }
}

fn main() -> Outcome<()> {
    let root = Path::new(REPOSITORY);
    let shipped = root.join(".deps/library/kicad.parts");
    let library = PartLibrary::new(Places { shipped, own: None, shapes: KicadShapes::installed() });
    let deps = SessionDeps {
        kernel: Arc::new(FakeKernel::new()),
        repository: Arc::new(MemoryRepository::new()),
        library: Arc::new(library),
    };
    let session = Arc::new(Session::open(deps, HostMode::App)?);
    let router = FakeRouter::new(|_, _| Err(RouterError::Stopped));
    let jobs = Arc::new(RoutingJobs::new(Arc::clone(&session), Arc::new(router), |_| {}));
    let simulations = SimulationJobs::new(Arc::clone(&session), Arc::new(FakeSimulator::at_rest(&[])), |_| {});
    let renderer = Arc::new(LazyRenderer::default());
    let tools = AgentTools::new(Arc::clone(&session), jobs, Arc::new(simulations), renderer);
    let agent = Agent { tools, session };

    let circuit = draw_circuit(&agent)?;
    let board = lay_out(&agent, &circuit)?;
    let project = agent.session.snapshot().project.clone();
    let (page, circuit) = (project.circuits[0].pages[0].id, project.circuits[0].id);
    let layers = ["*.Cu", "*.SilkS", "Edge.Cuts"];
    let view = json!({ "type": "board", "board": board, "view": { "layers": layers, "top": "F.Cu" } });
    let sample = json!({
        "circuits": project.circuits,
        "boards": project.boards,
        "symbols": project.symbols,
        "footprints": project.footprints,
        "scenes": {
            "page": drawn(&agent, &SceneRequest::Page { circuit, page })?,
            "board": drawn(&agent, &serde_json::from_value(view)?)?,
        },
    });
    let path = root.join(SAMPLE);
    fs::create_dir_all(path.parent().ok_or("the sample has no folder")?)?;
    fs::write(&path, serde_json::to_string(&sample)?)?;
    println!("{SAMPLE}: written");
    Ok(())
}

fn drawn(agent: &Agent, request: &SceneRequest) -> Outcome<String> {
    Ok(STANDARD.encode(agent.session.view().scene(request)?.update_for(&BTreeMap::new()).encode()?))
}

fn draw_circuit(agent: &Agent) -> Outcome<Value> {
    let circuit = agent.change("add_circuit", json!({ "name": "Blinker" }))?["circuit"].clone();
    let part = |reference: &str, symbol: &str, value: &str, footprint: &str| json!({ "reference": reference, "symbol": symbol, "value": value, "footprint": footprint });
    let components = [
        part("U1", "MCU_Microchip_ATtiny:ATtiny85-20S", "ATtiny85", "Package_SO:SOIC-8_5.3x5.3mm_P1.27mm"),
        part("J1", "Connector:AVR-ISP-6", "Programmer", "Connector_PinHeader_2.54mm:PinHeader_2x03_P2.54mm_Vertical"),
        part("C1", "Device:C", "100n", "Capacitor_SMD:C_0603_1608Metric"),
        part("R1", "Device:R", "10k", "Resistor_SMD:R_0603_1608Metric"),
        part("R2", "Device:R", "330", "Resistor_SMD:R_0603_1608Metric"),
        part("D1", "Device:LED", "green", "LED_SMD:LED_0603_1608Metric"),
    ];
    let connect = |net: &str, pins: &[&str]| json!({ "type": "connect", "net": net, "pins": pins });
    let edits = json!([
        { "type": "add_components", "components": components },
        connect("VCC", &["U1.8", "C1.1", "J1.2", "R1.1"]),
        connect("GND", &["U1.4", "C1.2", "J1.6", "D1.1"]),
        connect("RESET", &["U1.1", "R1.2", "J1.5"]),
        connect("MISO", &["U1.6", "J1.1"]),
        connect("SCK", &["U1.7", "J1.3"]),
        connect("MOSI", &["U1.5", "J1.4"]),
        connect("BLINK", &["U1.3", "R2.1"]),
        connect("LED", &["R2.2", "D1.2"]),
    ]);
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }))?;
    Ok(circuit)
}

fn lay_out(agent: &Agent, circuit: &Value) -> Outcome<Value> {
    let outline = json!([
        { "type": "rectangle", "from": [0, 0], "to": [36, 24] },
        { "type": "circle", "center": [3, 3], "radius": 1.1 },
        { "type": "circle", "center": [33, 21], "radius": 1.1 },
    ]);
    let arguments = json!({ "name": "Blinker", "circuit": circuit, "outline": outline });
    let board = agent.change("add_board", arguments)?["board"].clone();
    let place = |component: &str, at: [f64; 2], angle: f64| json!({ "type": "place", "component": component, "at": at, "angle": angle });
    let edits = [
        place("J1", [4.0, 15.0], 0.0),
        place("U1", [18.0, 12.0], 0.0),
        place("C1", [18.0, 17.0], 180.0),
        place("R1", [11.0, 17.0], 180.0),
        place("R2", [18.0, 6.0], 0.0),
        place("D1", [25.0, 6.0], 180.0),
    ];
    agent.change("edit_board", json!({ "board": board, "edits": edits }))?;
    agent.change("edit_board", json!({ "board": board, "edits": tracks() }))?;
    Ok(board)
}

/// Two parts keep an open connection to GND, so that the demo has some to show.
fn tracks() -> Vec<Value> {
    let track = |net: &str, layer: &str, points: &[[f64; 2]]| json!({ "type": "add_track", "net": net, "layer": layer, "points": points });
    let via = |net: &str, at: [f64; 2]| json!({ "type": "add_via", "net": net, "at": at });
    vec![
        track("VCC", "F.Cu", &[[21.5875, 13.905], [21.5875, 15.5], [20.0875, 17.0], [18.775, 17.0]]),
        track(
            "VCC",
            "F.Cu",
            &[[18.775, 17.0], [18.775, 18.3], [17.875, 19.2], [8.0, 19.2], [6.54, 17.74], [6.54, 15.0]],
        ),
        track("VCC", "F.Cu", &[[11.825, 17.0], [11.825, 19.2]]),
        track("RESET", "F.Cu", &[[14.4125, 13.905], [12.4, 13.905], [10.175, 16.13], [10.175, 17.0]]),
        track(
            "RESET",
            "F.Cu",
            &[[12.4, 13.905], [8.9, 10.405], [8.9, 8.9], [8.1, 8.1], [4.7, 8.1], [4.0, 8.8], [4.0, 9.92]],
        ),
        track("BLINK", "F.Cu", &[[14.4125, 11.365], [16.4, 11.365], [16.4, 6.775], [17.175, 6.0]]),
        track("LED", "F.Cu", &[[18.825, 6.0], [24.2125, 6.0]]),
        track("GND", "F.Cu", &[[14.4125, 10.095], [12.6, 10.095]]),
        via("GND", [12.6, 10.095]),
        track("GND", "B.Cu", &[[12.6, 10.095], [6.715, 10.095], [6.54, 9.92]]),
        track("SCK", "F.Cu", &[[21.5875, 12.635], [23.4, 12.635]]),
        via("SCK", [23.4, 12.635]),
        track("SCK", "B.Cu", &[[23.4, 12.635], [22.305, 13.73], [5.27, 13.73], [4.0, 12.46]]),
        track("MOSI", "F.Cu", &[[21.5875, 10.095], [23.4, 10.095]]),
        via("MOSI", [23.4, 10.095]),
        track("MOSI", "B.Cu", &[[23.4, 10.095], [21.035, 12.46], [6.54, 12.46]]),
        track("MISO", "F.Cu", &[[21.5875, 11.365], [24.2, 11.365]]),
        via("MISO", [24.2, 11.365]),
        track("MISO", "B.Cu", &[[24.2, 11.365], [24.2, 15.0], [22.6, 16.6], [5.6, 16.6], [4.0, 15.0]]),
    ]
}
