//! An AI client that drives the built MCP server, with and without the app, on real geometry.

use std::{path::Path, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer};
use allsmith_attach_channel::AttachServer;
use allsmith_doc_model::{Command, TestSetupId};
use allsmith_electronics_model::{CircuitEdit, SavedSetup};
use allsmith_project_store::{FolderRepository, ProjectRepository};
use allsmith_router_client::RouterProgram;
use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::{Actor, HostMode, Session, testing::samples::box_part};
use allsmith_simulation_jobs::SimulationJobs;
use allsmith_simulator_client::SimulatorProgram;
use serde_json::json;

use crate::support::{
    agent::Agent,
    assert_near, body, built,
    divider::routed_divider,
    filter::{halved, supply},
    open, resize, user,
};

const PLATE_VOLUME: f64 = 8000.0 - std::f64::consts::PI * 9.0 * 10.0;

/// The app without its window.
fn app(folder: &Path) -> (Arc<Session>, Arc<SimulationJobs>, AttachServer) {
    let session = Arc::new(open(folder, HostMode::App));
    let router = Arc::new(RouterProgram::beside(&built("cad-mcp")));
    let jobs = Arc::new(RoutingJobs::new(Arc::clone(&session), router, |_| {}));
    let simulator = Arc::new(SimulatorProgram::beside(&built("cad-mcp")));
    let simulations = Arc::new(SimulationJobs::new(Arc::clone(&session), simulator, |_| {}));
    let renderer = Arc::new(LazyRenderer::default());
    let tools = AgentTools::new(Arc::clone(&session), jobs, Arc::clone(&simulations), renderer);
    let access = AttachServer::start(folder, Arc::new(tools)).unwrap();
    (session, simulations, access)
}

#[test]
fn t_e2e_01_an_agent_without_the_app_builds_a_part_the_app_can_open() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let part = agent.plate_with_a_hole();
    let top = json!({ "part": part, "surface": "plane", "direction": [0, 0, 1] });
    assert_eq!(agent.client.call("get_topology", top).unwrap()["matches"], 1, "the wall of the hole is no top face");
    agent.client.finish();

    let session = open(folder.path(), HostMode::App);
    let project = &session.snapshot().project;
    assert_eq!((project.parts.len(), project.parts[0].name.as_str()), (1, "Plate"));
    assert_near(body(&session, project.parts[0].id).volume, PLATE_VOLUME);
}

#[test]
fn t_e2e_02_an_agent_works_in_the_open_app() {
    let folder = tempfile::tempdir().unwrap();
    let (session, _, _access) = app(folder.path());
    let mut agent = Agent::start(folder.path());
    let part = agent.plate_with_a_hole();

    let seen = session.snapshot();
    assert_eq!(json!(seen.project.parts[0].id), part);
    assert!(seen.dirty, "the user decides when to save");
    let base = seen.revision;
    session.undo(Actor::User, None).unwrap();
    assert_near(body(&session, seen.project.parts[0].id).volume, 8000.0);
    assert_eq!(session.snapshot().revision, base + 1);

    drop((session, _access));
    agent.client.finish();
    let saved = FolderRepository::open(folder.path()).unwrap().load().unwrap();
    assert!(!format!("{saved:?}").contains("Plate"), "nothing was saved: {saved:?}");
}

#[test]
fn t_e2e_03_an_agent_that_missed_an_edit_has_to_read_again() {
    let folder = tempfile::tempdir().unwrap();
    let (session, _, _access) = app(folder.path());
    let sample = box_part("Block", [30.0, 20.0, 10.0]);
    user(&session, sample.commands.clone()).unwrap();
    let mut agent = Agent::start(folder.path());

    user(&session, vec![resize(&sample, 15.0)]).unwrap();
    let kind = json!({ "type": "extrude", "sketch": sample.sketch, "distance": 40 });
    let edit = json!({ "part": sample.part, "feature": sample.extrude, "kind": kind });
    let mut late = edit.clone();
    late["base_revision"] = agent.revision.clone();
    let refused = agent.client.call("edit_feature", late).unwrap_err();
    assert_eq!(refused["code"], "STALE_REVISION", "{refused}");
    assert_near(body(&session, sample.part).volume, 9000.0);

    agent.revision = agent.client.call("get_model", json!({})).unwrap()["revision"].clone();
    agent.change("edit_feature", edit);
    assert_near(body(&session, sample.part).volume, 24000.0);
    agent.client.finish();
}

#[test]
#[ignore = "slow"]
fn t_e2e_07_an_agent_gets_a_picture_without_a_window() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let empty = agent.change("add_part", json!({ "name": "Nothing yet" }))["part"].clone();
    let plate = agent.plate_with_a_hole();
    let (nothing, picture) = (agent.picture(&empty), agent.picture(&plate));
    assert!(picture.starts_with("iVBORw0KGgo"), "not a PNG");
    assert!(picture.len() > nothing.len(), "the plate is not in the picture");
    agent.client.finish();
}

#[test]
fn a_script_builds_checks_and_draws_an_assembly_in_one_step() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let plate = agent.plate_with_a_hole();
    let build = |diameter: f64| {
        format!(
            "const plate = {plate}, radius = {diameter} / 2;
            const {{ part: pin }} = design.add_part({{ name: 'Pin' }});
            const circle = {{ type: 'circle', label: 'pin', center: [20, 10], radius }};
            const {{ sketch }} = design.add_sketch({{ part: pin, plane: {{ type: 'xy' }}, shapes: [circle] }});
            design.add_feature({{ part: pin, kind: {{ type: 'extrude', sketch, distance: 30 }} }});
            const {{ assembly }} = design.add_assembly({{ name: 'Pinned plate' }});
            const edits = [plate, pin].map((part) => ({{ type: 'add_instance', instance: {{ part }} }}));
            design.edit_assembly({{ assembly, edits }});
            const {{ overlaps }} = design.check_interference({{ assembly }});
            if (overlaps.length) throw new Error('the pin does not fit');
            const {{ drawing }} = design.add_drawing({{ name: 'Sheet' }});
            const kind = {{ type: 'base', model: {{ type: 'assembly', id: assembly }}, direction: 'front' }};
            design.edit_drawing({{ drawing, edits: [{{ type: 'add_view', view: {{ position: [150, 150], kind }} }}] }});
            const [view] = design.get_drawing({{ drawing }}).views;
            return [design.get_bom({{ assembly }}).rows.length, view.outcome.type];"
        )
    };
    let too_wide = json!({ "code": build(8.0), "base_revision": agent.revision });
    let refused = agent.client.call("run_script", too_wide).unwrap_err();
    assert!(refused["message"].as_str().unwrap().contains("the pin does not fit"), "{refused}");
    let before = agent.revision.as_u64().unwrap();
    let ran = agent.change("run_script", json!({ "code": build(6.0) }));
    assert_eq!((&ran["result"], &ran["revision"]), (&json!([2, "drawn"]), &json!(before + 1)));
    agent.client.finish();
}

#[test]
fn t_e2e_10_the_board_follows_what_agent_and_user_do_to_the_schematic() {
    let folder = tempfile::tempdir().unwrap();
    let (session, _, _access) = app(folder.path());
    let mut agent = Agent::start(folder.path());
    let (circuit, board) = routed_divider(&mut agent);
    let id = serde_json::from_value(board).unwrap();
    let on_board = || {
        let state = session.view().settled_board(id).unwrap();
        let mut names: Vec<_> = state.footprints.iter().map(|placed| placed.reference.clone()).collect();
        names.sort();
        (names.join(" "), state.board.tracks.len(), state.open_connections.len())
    };
    assert_eq!(on_board(), ("R1 R2".to_owned(), 6, 0));

    let edits = json!([{ "type": "delete_components", "components": ["R2"] }]);
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let (names, tracks, _) = on_board();
    assert_eq!((names.as_str(), tracks), ("R1", 6), "tracks stay when a component goes (A129)");

    session.undo(Actor::User, None).unwrap();
    assert_eq!(on_board(), ("R1 R2".to_owned(), 6, 0));
    agent.client.finish();
}

#[test]
fn t_e2e_22_user_and_agent_see_how_far_a_divider_can_be_off() {
    let folder = tempfile::tempdir().unwrap();
    let (session, simulations, _access) = app(folder.path());
    let mut agent = Agent::start(folder.path());
    let circuit = halved(&mut agent);
    let middle = json!({ "voltage": { "plus": { "net": "OUT" } } });
    let setup = json!({
        "sources": [supply()],
        "calculation": { "type": "at_rest" },
        "measurements": [{ "name": "middle", "of": middle, "value": { "type": "at_rest" } }],
        "variation": { "type": "tolerances", "way": { "type": "extremes" }, "of": { "resistors": 1 } },
    });
    let (id, setup) = (TestSetupId::new(), serde_json::from_value(setup).unwrap());
    let test_setup = SavedSetup { id, name: "At 5 V".into(), setup, shown: Vec::new() };
    let of = session.snapshot().project.circuits[0].id;
    user(&session, vec![Command::EditCircuit { circuit: of, edits: vec![CircuitEdit::SetTestSetup { test_setup }] }])
        .unwrap();

    let listed = agent.read("get_circuit", json!({ "circuit": circuit, "list": "test_setups" }));
    let saved = &listed["test_setups"][0];
    assert_eq!(saved["name"], "At 5 V");
    let read = agent.read("simulate_circuit", json!({ "circuit": circuit, "saved_setup": saved["id"] }));
    let shown = json!(simulations.results(of, id).unwrap().latest.expect("the agent has simulated it"));
    for (who, report) in [("agent", &read), ("user", &shown)] {
        let spread = &report["measurements"][0]["spread"];
        let ends = ["lowest", "highest"].map(|end| spread[end]["value"].as_f64().unwrap());
        assert_eq!(ends, [2.475, 2.525], "{who}: {report}");
    }
    assert_eq!((&shown["job"], &shown["actor"]), (&read["job"], &json!("agent")));
    agent.client.finish();
}
