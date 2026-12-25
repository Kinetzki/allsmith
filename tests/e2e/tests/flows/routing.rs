//! The real router beside the programs as they are built.

use std::{
    collections::BTreeMap,
    env, fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command as Program, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{BoardId, Command, PartId};
use allsmith_electronics_model::BoardEdit;
use allsmith_kicad_format::testing::kicad;
use allsmith_router_client::RouterProgram;
use allsmith_routing_jobs::{RouteRequest, RoutingJobs};
use allsmith_session::{Actor, HostMode, Recovery, RecoveryAnswer};
use serde_json::{Value, json};

use crate::support::{
    agent::{Agent, is_over},
    built, open, user,
};

const FOLDER_VARIABLE: &str = "ALLSMITH_ROUTING_TEST_FOLDER";

/// The router has to be gone this soon after whoever started it (Q9).
const GONE_AFTER: Duration = Duration::from_secs(2);

/// The tests look for the router among all programs that run, so only one of them may start it.
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn running_routers() -> u32 {
    let script = "$found = Get-CimInstance Win32_Process | Where-Object { \
                  \"$($_.ExecutablePath)\".StartsWith($env:ROUTER_FOLDER, 'OrdinalIgnoreCase') }; @($found).Count";
    let folder = built("cad-mcp").with_file_name("router");
    let mut look = Program::new("powershell");
    look.args(["-NoProfile", "-NonInteractive", "-Command", script]).env("ROUTER_FOLDER", folder);
    let output = look.output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim().parse().unwrap()
}

#[track_caller]
fn assert_router_goes(since: Instant) {
    // Looking takes about a second, so what counts is the time when it began.
    loop {
        let begun = since.elapsed();
        if running_routers() == 0 {
            return;
        }
        assert!(begun < GONE_AFTER, "the router still runs");
    }
}

/// Has 114 components. The router is through with it after one round or two.
const MIXER: &str = "multichannel/multichannel_mixer";
/// Has 160 components. The router needs many rounds for it.
const COLDFIRE: &str = "kit-dev-coldfire-xilinx_5213/kit-dev-coldfire-xilinx_5213";

/// A demo board of KiCad without the tracks that it has.
fn import(demo: &str, folder: &Path) -> BoardId {
    let project = kicad().join("share/kicad/demos").join(demo).with_extension("kicad_pro");
    let copy = folder.join("vendor");
    fs::create_dir(&copy).unwrap();
    for file in fs::read_dir(project.parent().unwrap()).unwrap() {
        let path = file.unwrap().path();
        if path
            .extension()
            .is_some_and(|kind| ["kicad_pro", "kicad_sch", "kicad_pcb"].iter().any(|known| kind == *known))
        {
            fs::copy(&path, copy.join(path.file_name().unwrap())).unwrap();
        }
    }
    let mut agent = Agent::start(folder);
    let path = format!("vendor/{}", project.file_name().unwrap().display());
    agent.change("import_kicad", json!({ "path": path }));
    agent.client.finish();

    let session = open(folder, HostMode::App);
    let board = Arc::clone(&session.snapshot().project.boards[0]);
    let copper = BoardEdit::Delete {
        tracks: board.tracks.iter().map(|track| track.id).collect(),
        vias: board.vias.iter().map(|via| via.id).collect(),
        areas: vec![],
        texts: vec![],
        drawings: vec![],
        loose: vec![],
    };
    user(&session, vec![Command::EditBoard { board: board.id, edits: vec![copper] }]).unwrap();
    session.save().unwrap();
    board.id
}

fn tracks_in(folder: &Path) -> usize {
    open(folder, HostMode::App).snapshot().project.boards[0].tracks.len()
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_mcp_06_when_its_client_leaves_the_last_finished_round_is_saved() {
    let _turn = turn();
    let folder = tempfile::tempdir().unwrap();
    let board = json!(import(COLDFIRE, folder.path()));
    let mut agent = Agent::start(folder.path());
    let report = agent.route(&board, |report| report["rounds"].as_u64() >= Some(1));
    assert_eq!(report["state"], "running", "nothing was left to do after one round: {report}");
    agent.client.finish();
    assert_router_goes(Instant::now());
    assert!(tracks_in(folder.path()) > 100);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_mcp_06_when_its_client_leaves_in_the_first_round_nothing_is_changed() {
    let _turn = turn();
    let folder = tempfile::tempdir().unwrap();
    let board = json!(import(MIXER, folder.path()));
    let mut agent = Agent::start(folder.path());
    let report = agent.route(&board, |_| true);
    assert_eq!((&report["state"], &report["rounds"]), (&json!("running"), &json!(0)));
    agent.client.finish();
    assert_router_goes(Instant::now());
    assert_eq!(tracks_in(folder.path()), 0);
}

#[test]
#[ignore = "not a test: the app that t_e2e_13 starts and kills"]
fn app_with_a_running_job() {
    let Some(folder) = env::var_os(FOLDER_VARIABLE) else { return };
    let session = Arc::new(open(Path::new(&folder), HostMode::App));
    let board = session.snapshot().project.boards[0].id;
    user(&session, vec![Command::AddPart { id: PartId::new(), name: "Unsaved".into() }]).unwrap();
    let router = Arc::new(RouterProgram::beside(&built("cad-mcp")));
    let jobs = RoutingJobs::new(session, router, |_| {});
    jobs.start(RouteRequest { actor: Actor::User, base_revision: None, board, nets: None }).unwrap();
    while running_routers() == 0 {}
    println!("routing");
    thread::sleep(Duration::from_secs(60));
}

/// Returns once its router runs.
fn start_app(folder: &Path) -> Child {
    let mut app = Program::new(env::current_exe().unwrap())
        .args(["--exact", "routing::app_with_a_running_job", "--ignored", "--nocapture"])
        .env(FOLDER_VARIABLE, folder)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(app.stdout.take().unwrap()).lines();
    assert!(lines.any(|line| line.unwrap().contains("routing")), "the app ended early");
    app
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_e2e_13_a_crash_while_routing_costs_nothing_that_was_there_before() {
    let _turn = turn();
    let folder = tempfile::tempdir().unwrap();
    let board = import(MIXER, folder.path());
    let mut app = start_app(folder.path());
    app.kill().unwrap();
    app.wait().unwrap();
    assert_router_goes(Instant::now());

    let session = open(folder.path(), HostMode::App);
    assert_eq!(session.recovery(), Recovery::Available);
    session.recover(RecoveryAnswer::Restore).unwrap();
    let project = session.snapshot().project.clone();
    assert_eq!(project.parts[0].name, "Unsaved");
    assert_eq!((project.boards[0].id, project.boards[0].tracks.len()), (board, 0));
    user(&session, vec![Command::DeleteBoard { board }]).unwrap();
}

/// How often KiCad finds a track or via too near to something, too narrow or the like, by the name of its rule.
fn wrong_copper_in_kicad(board: &Path) -> BTreeMap<String, usize> {
    const RULES: [&str; 10] = [
        "annular_width",
        "clearance",
        "copper_edge_clearance",
        "drill_out_of_range",
        "hole_clearance",
        "hole_to_hole",
        "shorting_items",
        "track_width",
        "tracks_crossing",
        "via_diameter",
    ];
    let report = board.with_extension("json");
    let mut check = Program::new(kicad().join("bin/kicad-cli.exe"));
    let output = check.args(["pcb", "drc", "--format", "json", "--output"]).arg(&report).arg(board).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    let mut found = BTreeMap::new();
    for violation in report["violations"].as_array().unwrap() {
        let rule = violation["type"].as_str().unwrap();
        let is_copper = |item: &Value| {
            let what = item["description"].as_str().unwrap();
            what.starts_with("Track") || what.starts_with("Via")
        };
        if RULES.contains(&rule) && violation["items"].as_array().unwrap().iter().any(is_copper) {
            *found.entry(rule.to_owned()).or_default() += 1;
        }
    }
    found
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_seam_42_two_rounds_close_most_connections_and_kicad_agrees_with_the_result() {
    let _turn = turn();
    let folder = tempfile::tempdir().unwrap();
    let board = json!(import(MIXER, folder.path()));
    let mut agent = Agent::start(folder.path());
    let count =
        |agent: &mut Agent| agent.read("get_board", json!({ "board": board }))["open_connections"].as_u64().unwrap();
    let before = count(&mut agent);
    let report = agent.route(&board, |report| is_over(report) || report["rounds"].as_u64() >= Some(2));
    let stopped = agent.read("route_board", json!({ "job": report["job"], "stop": true }));
    assert_eq!(stopped["state"], "done", "{stopped}");
    agent.revision = stopped["revision"].clone();
    let after = count(&mut agent);
    println!("open connections: {before}, after two rounds {after}. {stopped}");
    assert!(before > 100 && after * 4 < before, "{before} open connections became {after}");
    assert_eq!(stopped["open_connections"], after);

    let item = json!({ "type": "board", "id": board });
    agent.read("export_file", json!({ "item": item, "format": "kicad", "path": "routed" }));
    agent.client.finish();
    let saved = folder.path().join("routed").join("routed.kicad_pcb");
    assert_eq!(wrong_copper_in_kicad(&saved), BTreeMap::new());
}

#[test]
#[ignore = "slow"]
fn t_e2e_11_an_agent_goes_from_a_circuit_to_copper() {
    let _turn = turn();
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let circuit = agent.change("add_circuit", json!({ "name": "Ladder" }))["circuit"].clone();
    let resistor = json!({ "symbol": "Device:R", "value": "10k", "footprint": "Resistor_SMD:R_0603_1608Metric" });
    let mut edits = vec![json!({ "type": "add_components", "components": vec![resistor; 30] })];
    // Fifteen dividers between the same two supplies.
    for number in 1..=15 {
        let (upper, lower) = (format!("R{number}"), format!("R{}", number + 15));
        let middle = json!([format!("{upper}.2"), format!("{lower}.1")]);
        edits.push(json!({ "type": "connect", "net": format!("OUT{number}"), "pins": middle }));
    }
    let ends = |first: u32, pin: u32| -> Vec<_> { (first..first + 15).map(|n| format!("R{n}.{pin}")).collect() };
    edits.push(json!({ "type": "connect", "net": "VCC", "pins": ends(1, 1) }));
    edits.push(json!({ "type": "connect", "net": "GND", "pins": ends(16, 2) }));
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));

    let outline = json!([{ "type": "rectangle", "from": [0, 0], "to": [60, 40] }]);
    let board = json!({ "name": "Ladder", "circuit": circuit, "outline": outline });
    let board = agent.change("add_board", board)["board"].clone();
    let arranged = agent.change("arrange_board", json!({ "board": board }));
    assert_eq!((&arranged["placed"], &arranged["without_room"]["total"]), (&json!(30), &json!(0)), "{arranged}");
    let open = arranged["open_connections"].as_u64().unwrap();
    assert_eq!(open, 15 + 14 + 14);

    let before = agent.revision.as_u64().unwrap();
    let first = agent.route(&board, is_over);
    assert_eq!((&first["state"], &first["open_connections"]), (&json!("done"), &json!(0)), "{first}");
    assert_eq!(agent.revision, before + 1);

    agent.change("undo", json!({}));
    let count = |agent: &mut Agent| agent.read("get_board", json!({ "board": board }))["open_connections"].clone();
    assert_eq!(count(&mut agent), open);
    let started = agent.route(&board, |_| true);
    let stopped = agent.read("route_board", json!({ "job": started["job"], "stop": true }));
    assert!(is_over(&stopped), "{stopped}");
    if stopped["state"] == "done" {
        agent.revision = stopped["revision"].clone();
        agent.change("undo", json!({}));
    }
    assert_eq!(count(&mut agent), open);

    let again = agent.route(&board, is_over);
    assert_eq!((&again["state"], &again["open_connections"]), (&json!("done"), &json!(0)), "{again}");
    let problems = agent.read("get_problems", json!({ "item": { "type": "board", "id": board } }));
    assert_eq!(problems["errors"], 0, "{problems}");
    // One step back takes the tracks away, the next one the places.
    agent.change("undo", json!({}));
    assert_eq!(count(&mut agent), open);
    agent.change("undo", json!({}));
    let places = agent.read("get_problems", json!({ "item": { "type": "board", "id": board } }));
    let rules = places["rules"].as_array().unwrap();
    assert!(rules.iter().any(|rule| rule["rule"] == "not_placed" && rule["count"] == 30), "{places}");
    agent.client.finish();
}
