//! An AI client that drives the built MCP server, with and without the app, on real geometry.

use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};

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
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use crate::support::{
    agent::Agent,
    assert_near, body, built,
    divider::routed_divider,
    filter::{halved, supply},
    has_line, open, pdf_reader, resize, user,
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
#[ignore = "slow"]
fn t_e2e_31_an_agent_shows_an_assembly_pulled_apart_in_a_picture_and_on_a_drawing() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let plate = agent.plate_with_a_hole();
    let lid = agent.change("add_part", json!({ "name": "Lid" }))["part"].clone();
    let outline = json!([{ "type": "rectangle", "label": "base", "min": [0, 0], "max": [40, 20] }]);
    let sketch = json!({ "part": lid, "plane": { "type": "xy" }, "shapes": outline });
    let sketch = agent.change("add_sketch", sketch)["sketch"].clone();
    let kind = json!({ "type": "extrude", "sketch": sketch, "distance": 5 });
    agent.change("add_feature", json!({ "part": lid, "kind": kind }));
    let assembly = agent.change("add_assembly", json!({ "name": "Box" }))["assembly"].clone();
    let on_top = json!({ "translation": [0, 0, 10], "rotation": [0, 0, 0, 1] });
    let edits = json!([
        { "type": "add_instance", "instance": { "part": plate, "grounded": true } },
        { "type": "add_instance", "instance": { "part": lid, "placement": on_top } },
    ]);
    agent.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    agent.client.finish();
    let saved = || fs::read(folder.path().join(format!("assemblies/{}.json", assembly.as_str().unwrap()))).unwrap();
    let before = saved();

    let mut agent = Agent::start(folder.path());
    let model = json!({ "type": "assembly", "id": assembly });
    let [together, apart, again] =
        [0.0, 0.5, 0.5].map(|exploded| agent.view(json!({ "model": model, "from": "front", "exploded": exploded })));
    assert!(together != apart && apart == again);

    let drawing = agent.change("add_drawing", json!({ "name": "Box" }))["drawing"].clone();
    let kind = json!({ "type": "base", "model": model, "direction": "front", "exploded": 0.5 });
    let edits = json!([{ "type": "add_view", "view": { "position": [200, 150], "kind": kind } }]);
    agent.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    let item = json!({ "type": "drawing", "id": drawing });
    agent.read("export_file", json!({ "item": item, "format": "pdf", "path": "box.pdf" }));
    agent.client.finish();

    let page = pdf_reader::read(&fs::read(folder.path().join("box.pdf")).unwrap());
    let lines: Vec<_> = page.strokes.into_iter().map(|stroke| stroke.points).collect();
    // Fully apart, 2 mm lie between them, which is a twentieth of the 40 mm. The middle of the view is at 150.
    let is_drawn = |height: f64| has_line(&lines, [180.0, 220.0].map(|x| [x, 150.0 - 8.0 + height]));
    assert_eq!([0.0, 10.0, 11.0, 16.0].map(is_drawn), [true; 4], "both edges of the plate, then those of the lid");
    assert_eq!(saved(), before, "the assembly itself has not changed");
}

/// Every file of a project, without the folder in which allsmith keeps things for itself, such as 3D shapes.
fn files_below(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let paths = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let paths = paths.filter(|path| !path.ends_with(".allsmith"));
    let (folders, files): (Vec<_>, Vec<_>) = paths.partition(|path| path.is_dir());
    let files = files.into_iter().map(|path| (path.clone(), fs::read(path).unwrap()));
    folders.iter().flat_map(|folder| files_below(folder)).chain(files).collect()
}

fn pixels(picture: &str) -> Vec<[u8; 4]> {
    let png = STANDARD.decode(picture).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut bytes).unwrap();
    bytes.as_chunks().0.to_vec()
}

#[test]
#[ignore = "slow"]
fn t_e2e_51_an_agent_sees_a_board_as_it_will_be_made() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let (_, board) = routed_divider(&mut agent);
    agent.client.finish();
    let saved = files_below(folder.path());

    let mut agent = Agent::start(folder.path());
    let model = json!({ "type": "board", "id": board });
    let picture = pixels(&agent.view(json!({ "model": model, "from": "top", "width": 2048, "height": 1536 })));
    agent.client.finish();
    let count = |is_seen: fn(&[i32; 3]) -> bool| {
        let colors = picture.iter().map(|[red, green, blue, _]| [*red, *green, *blue].map(i32::from));
        colors.filter(is_seen).count()
    };
    let green = count(|&[red, green, blue]| green - red.max(blue) > 30);
    let gold = count(|&[red, _, blue]| red - blue > 90);
    // The background is light as well, but has more blue than red.
    let white = count(|&[red, green, blue]| red.min(green).min(blue) > 230 && red >= blue);
    assert!(green > 100_000 && gold > 100 && white > 100, "{green} green, {gold} gold and {white} white pixels");
    assert_eq!(files_below(folder.path()), saved);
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
